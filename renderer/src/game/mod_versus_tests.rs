//! Mod API for versus mods (`docs/dev/research/mod-versus.md`, stage 1): players on hooks, slots,
//! per-player cash, spawning on a path, `before_fire`'s target / skip, `before_ability`,
//! `before_round_start`. Co-op peers given the same frames agree.
use super::*;
use crate::mod_wasm::test_guest::{cmd, data, V, BUFFER};
use crate::coop_game::Replica;
use crate::mod_runtime::{Definition, Runtime};
use rrbtd6_coop::{Action, Frame, Input};

fn original() -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")).expect("game.json")
}
fn game_with(scripts: Vec<Definition>) -> Game {
    let mut d: crate::data::GameData = serde_json::from_str(&original()).unwrap();
    d.mode = String::new();
    let mut g = Game::new(d);
    g.cash = 5000.0;
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    g
}
fn rhai(source: &str) -> Definition {
    Definition { present: Default::default(), api: 2, id: "m:s".into(), source: source.into(), module: String::new(), digest: String::new(), bytes: Default::default(), tick_interval: 1 }
}
fn wasm(text: &str) -> Definition {
    Definition { present: Default::default(), api: 2, id: "m:w".into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(wat::parse_str(text).unwrap()) }
}
/// A two-player co-op game and its replica.
fn coop(scripts: Vec<Definition>) -> (Game, Replica) {
    let mut g = game_with(scripts);
    let mut r = Replica::new(vec![0, 1]).unwrap();
    r.prepare(&mut g).unwrap();
    (g, r)
}
fn spot(g: &Game, kind: &str, nth: usize) -> [f32; 2] {
    let def = g.tower_defs.iter().position(|(n, _)| n == kind).unwrap();
    (-28..=28).flat_map(|x| (-20..=20).map(move |z| [x as f32 * 6.0, z as f32 * 6.0])).filter(|&p| g.can_place(def, p)).nth(nth * 40).expect("a spot")
}
/// The script's `this`, as JSON-ish text.
fn state(g: &Game, id: &str) -> String { g.mod_runtime.debug_state(id) }
/// `this.<key>` is `value` (as Rhai prints it).
fn has(g: &Game, id: &str, kv: &str) -> bool {
    let (k, v) = kv.split_once(": ").unwrap();
    let part = format!("\"{k}\": {v}");
    let s = state(g, id);
    s.contains(&format!("{part},")) || s.contains(&format!("{part}}}")) || panic!("{part} not in {s}")
}
struct Frames { n: u64, seq: [u64; 4] }
impl Frames {
    fn new() -> Self { Self { n: 0, seq: [0; 4] } }
    fn of(&mut self, acts: Vec<(u8, Action)>) -> Frame {
        self.n += 1;
        Frame { number: self.n, actions: acts.into_iter().map(|(slot, action)| { self.seq[slot as usize] += 1; Input { slot, sequence: self.seq[slot as usize], action } }).collect() }
    }
}
fn wallets(g: &Game) -> [f64; 4] { g.coop_wallets.as_ref().unwrap().balances }

// ---- 1. Player information ----

const PLAYERS: &str = r#"
fn before_place(ctx) { this.bp = ctx.event.player; #{} }
fn on_tower_placed(ctx) { this.placed = ctx.event.player; this.placed_ctx = ctx.player; this.id = ctx.event.id; [] }
fn on_tower_upgraded(ctx) { this.up = ctx.event.player; this.up_tower = ctx.event.tower.player; [] }
fn on_round_start(ctx) { this.rs = ctx.event.player; [] }
fn on_tick(ctx) { this.tick = ctx.player; if this.id != () { this.tp = get(tower_ref(this.id), "tower.player"); } [] }
"#;

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_player_on_hooks_coop_rhai() {
    let make = || coop(vec![rhai(PLAYERS)]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let at = spot(&ga, "DartMonkey", 0);
    let mut f = Frames::new();
    let place = f.of(vec![(1, Action::Place { kind: "DartMonkey".into(), at })]);
    for (g, r) in [(&mut ga, &mut ra), (&mut gb, &mut rb)] { r.apply(g, &place).unwrap(); }
    assert!(has(&ga, "m:s", "bp: 1") && has(&ga, "m:s", "placed: 1") && has(&ga, "m:s", "placed_ctx: 1"), "the placer, before it is claimed");
    assert!(has(&ga, "m:s", "tick: -1") && has(&ga, "m:s", "tp: 1.0"), "the step's own work is -1; the tower is player 1's");
    let id = ga.towers.iter().find(|t| t.sub.is_none()).unwrap().id;
    let frames = [f.of(vec![(1, Action::Upgrade { tower: id, path: 0 })]), f.of(vec![(0, Action::StartRound)])];
    for fr in &frames {
        assert_eq!(ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    assert!(has(&ga, "m:s", "up: 1") && has(&ga, "m:s", "up_tower: 1") && has(&ga, "m:s", "rs: 0"));
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_player_on_hooks_single_player() {
    let mut g = game_with(vec![rhai(PLAYERS)]);
    let def = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
    let at = spot(&g, "DartMonkey", 0);
    assert!(g.place(def, at));
    g.start_round();
    g.step();
    assert!(has(&g, "m:s", "bp: 0") && has(&g, "m:s", "placed: 0") && has(&g, "m:s", "rs: 0") && has(&g, "m:s", "tick: 0") && has(&g, "m:s", "tp: 0.0"));
}

/// Wasm: `num` 190 (`ctx.player`) and 173 (`event.player`) in `on_tower_placed`,
/// paid as cash so the test reads them from the wallets (191 is read through Rhai's `get` above).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_player_on_hooks_coop_wasm() {
    let (ten, twenty) = (cmd("cash", vec![("amount", V::F(10.0))]), cmd("cash", vec![("amount", V::F(20.0))]));
    let text = &format!(r#"(module
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (memory (export "memory") 1)
        {BUFFER}
        {d10}
        {d20}
        (func (export "on_tower_placed")
            (if (f64.eq (call $num (i32.const 173)) (f64.const 1)) (then (call $send (i32.const 0) (i32.const {n10}))))
            (if (f64.eq (call $num (i32.const 190)) (f64.const 1)) (then (call $send (i32.const 64) (i32.const {n20}))))))"#, d10 = data(0, &ten), d20 = data(64, &twenty), n10 = ten.len(), n20 = twenty.len());
    let (mut g, mut r) = coop(vec![wasm(text)]);
    let at = spot(&g, "DartMonkey", 0);
    let before = wallets(&g);
    let mut f = Frames::new();
    r.apply(&mut g, &f.of(vec![(1, Action::Place { kind: "DartMonkey".into(), at })])).unwrap();
    let cost = g.towers.iter().find(|t| t.sub.is_none()).unwrap().invested;
    assert_eq!(wallets(&g)[1], before[1] - cost + 30.0, "both reads are player 1, paid to the placer");
    assert_eq!(wallets(&g)[0], before[0]);
}

/// A spot for `kind` within reach of the track at `distance`.
fn near_track(g: &Game, kind: &str, distance: f32) -> [f32; 2] {
    let def = g.tower_defs.iter().position(|(n, _)| n == kind).unwrap();
    [100.0f32, 140.0, 180.0, 220.0, 260.0].into_iter().flat_map(|d| { let c = g.track.pos(distance + d - 100.0); (5..20).flat_map(move |r| (0..32).map(move |k| { let a = k as f32 / 32.0 * std::f32::consts::TAU; [c[0] + r as f32 * 2.0 * a.cos(), c[1] + r as f32 * 2.0 * a.sin()] })) })
        .find(|&p| g.can_place(def, p)).expect("a spot by the track")
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_source_player_and_bloon_paths() {
    let script = r#"
fn on_bloon_spawn(ctx) { this.sp = ctx.event.path; [] }
fn on_bloon_gone(ctx) { if ctx.event.reason == "popped" { this.gp = ctx.event.source.player; this.gpath = ctx.event.path; } [] }
fn on_hit(ctx) { this.hp = ctx.event.source.player; }
"#;
    let (mut g, mut r) = coop(vec![rhai(script)]);
    let at = near_track(&g, "DartMonkey", 60.0);
    let mut f = Frames::new();
    r.apply(&mut g, &f.of(vec![(1, Action::Place { kind: "DartMonkey".into(), at }), (0, Action::StartRound)])).unwrap();
    for _ in 0..200 {
        r.apply(&mut g, &f.of(vec![])).unwrap();
        if g.popped > 0 { break; }
    }
    assert!(g.popped > 0, "the dart popped something");
    assert!(has(&g, "m:s", "sp: 0") && has(&g, "m:s", "gp: 1") && has(&g, "m:s", "gpath: 0") && has(&g, "m:s", "hp: 1"));
}

// ---- 2. Players and slots ----

const SLOTS: &str = r#"
fn on_match_start(ctx) { this.start = ctx.event.players; this.count = player_count(); this.c1 = cash_of(1); this.c3 = cash_of(3); [] }
fn on_player_left(ctx) { this.left = ctx.event.player; this.after = ctx.event.players; this.now = players(); this.ctxp = ctx.player; [] }
"#;
fn leave_game(keep: bool) -> (Game, Replica, u64, [f64; 4]) {
    let src = if keep { format!("{SLOTS} fn before_player_left(ctx) {{ this.asked = ctx.event.player; #{{cancel: true}} }}") } else { SLOTS.to_owned() };
    let make = || coop(vec![rhai(&src)]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let at = spot(&ga, "DartMonkey", 0);
    let mut f = Frames::new();
    let frames = [f.of(vec![(1, Action::Place { kind: "DartMonkey".into(), at })]), f.of(vec![(1, Action::Leave)])];
    let mut before = [0.0; 4];
    for fr in &frames {
        if fr.number == 2 { before = wallets(&ga); }
        assert_eq!(ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    let id = ga.towers.iter().find(|t| t.sub.is_none()).unwrap().id;
    (ga, ra, id, before)
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_players_and_leave_redistributes_by_default() {
    let (g, r, id, before) = leave_game(false);
    assert!(has(&g, "m:s", "start: [0, 1]") && has(&g, "m:s", "count: 2") && has(&g, "m:s", "c3: ()"));
    assert!(has(&g, "m:s", "left: 1") && has(&g, "m:s", "after: [0]") && has(&g, "m:s", "now: [0]") && has(&g, "m:s", "ctxp: -1"));
    assert!(r.owns(0, id), "the leaver's tower went to the one left");
    assert_eq!(wallets(&g)[0], before[0] + before[1]);
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_leave_redistribution_can_be_cancelled() {
    let (g, r, id, before) = leave_game(true);
    assert!(has(&g, "m:s", "asked: 1") && has(&g, "m:s", "left: 1") && has(&g, "m:s", "after: [0]"));
    assert!(r.owns(1, id) && !r.owns(0, id), "the tower stays the leaver's");
    assert_eq!(wallets(&g), [before[0], 0.0, 0.0, 0.0], "their cash went with them");
    assert_eq!(g.coop_wallets.as_ref().unwrap().players, vec![0]);
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_players_single_player() {
    let mut g = game_with(vec![rhai(SLOTS)]);
    g.step();
    assert!(has(&g, "m:s", "start: [0]") && has(&g, "m:s", "count: 1") && has(&g, "m:s", "c1: ()"));
}

// ---- 3. Cash ----

/// `cash` from `on_tick` (outside any action) in co-op: once lost (the step overwrote `g.cash`
/// with the wallets' total), now split evenly among the players.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_cash_outside_an_action_is_split() {
    let (mut g, mut r) = coop(vec![rhai(r#"fn on_tick(ctx) { if this.paid == () { this.paid = true; return [#{op: "cash", amount: 100}]; } [] }"#)]);
    let before = wallets(&g);
    let mut f = Frames::new();
    r.apply(&mut g, &f.of(vec![])).unwrap();
    assert_eq!(wallets(&g), [before[0] + 50.0, before[1] + 50.0, 0.0, 0.0]);
}

/// `cash` with `player`: that wallet, in an action (the actor's is caught up first) or outside
/// one; a slot not in the match changes nothing; `cash_of` reads the actor's live cash.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_cash_per_player() {
    let script = r#"
fn on_round_start(ctx) { this.mine = cash_of(ctx.player); [#{op: "cash", amount: 10, player: 0}, #{op: "cash", amount: 1}, #{op: "cash", amount: 5, player: 3}] }
fn on_tick(ctx) { if this.paid == () { this.paid = true; return [#{op: "cash", amount: 7, player: 1}, #{op: "cash", amount: -1e9, player: 0}]; } [] }
"#;
    let make = || coop(vec![rhai(script)]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let before = wallets(&ga);
    let mut f = Frames::new();
    let frames = [f.of(vec![]), f.of(vec![(1, Action::StartRound)])];
    for fr in &frames {
        assert_eq!(ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    let w = wallets(&ga);
    assert_eq!(w[0], 10.0, "cleared to 0 by the tick, then 10 from the round start (+ pops: none yet)");
    assert_eq!(w[1], before[1] + 7.0 + 1.0);
    assert!(has(&ga, "m:s", &format!("mine: {:?}", before[1] + 7.0)));
    // Single player: only player 0.
    let mut g = game_with(vec![rhai(script)]);
    g.step();
    g.start_round();
    assert_eq!(g.cash, 10.0 + 1.0, "the tick's -1e9 to player 0 clamps at 0; player 1 and 3 aren't there");
}

// ---- 4. Spawning on a path ----

fn quad(scripts: Vec<Definition>) -> Game {
    let mut d: crate::data::GameData = serde_json::from_str(&original()).unwrap();
    d.mode = String::new();
    let mp = concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/maps/quad/map.json");
    d.map = serde_json::from_str(&std::fs::read_to_string(mp).unwrap()).unwrap();
    let mut g = Game::new(d);
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    g
}

/// `spawn` with `path` puts every bloon on that track (without, they take the spawn tracks in
/// turn); `camo` picks the variant; `on_bloon_spawn` reports the track.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_spawn_on_a_path() {
    let script = r#"
fn on_round_start(ctx) { [#{op: "spawn", name: "Pink", count: 3, spacing: 0.1, path: 2}, #{op: "spawn", name: "Blue", count: 1, spacing: 0, camo: true}] }
fn on_bloon_spawn(ctx) { if ctx.event.bloon == "Pink" { this.paths += [ctx.event.path]; } [] }
fn on_match_start(ctx) { this.paths = []; [] }
"#;
    let mut g = quad(vec![rhai(script)]);
    assert!(g.tracks.len() >= 3);
    g.step();
    g.start_round();
    for _ in 0..30 { g.step(); }
    let pinks: Vec<u8> = g.bloons.iter().filter(|b| g.mod_bloon_name(b.kind) == "Pink").map(|b| b.path).collect();
    assert_eq!(pinks, [2, 2, 2]);
    assert!(has(&g, "m:s", "paths: [2, 2, 2]"));
    assert!(g.bloons.iter().any(|b| g.mod_bloon_name(b.kind) == "BlueCamo"));
    // A track the map doesn't have: refused (the script is disabled).
    let mut g = quad(vec![rhai(r#"fn on_round_start(ctx) { [#{op: "spawn", name: "Red", count: 1, spacing: 0, path: 40}] }"#)]);
    g.start_round();
    assert!(!g.mod_runtime.active());
}

// ---- 5. before_fire: player, target, skip, target override ----

/// A dart by the track's start and `n` Reds behind each other.
fn dart_and_reds(scripts: Vec<Definition>, n: u32) -> Game {
    let mut g = game_with(scripts);
    let def = g.tower_defs.iter().position(|(k, _)| k == "DartMonkey").unwrap();
    let at = near_track(&g, "DartMonkey", 60.0);
    assert!(g.place(def, at));
    g.step();
    assert!(g.sandbox_spawn("Red", false, false, false, n, 0.25));
    g
}

/// `skip` passes over the aimed bloon: the next emission (a step or two later, not a whole
/// cooldown) goes at another one, and the skipped one is never aimed at again.
fn skip_next(kind: &str, mode: TargetMode) {
    let script = r#"
fn before_fire(ctx) {
    if ctx.event.target == () { return #{}; }
    if this.skipped == () { this.skipped = ctx.event.target; this.at = ctx.tick; this.player = ctx.event.player; this.path = ctx.event.path; return #{skip: true}; }
    if ctx.event.target == this.skipped { this.again = true; }
    if this.next == () { this.next = ctx.event.target; this.gap = ctx.tick - this.at; }
    #{}
}"#;
    let mut g = game_with(vec![rhai(script)]);
    let def = g.tower_defs.iter().position(|(k, _)| k == kind).unwrap();
    assert!(g.place(def, near_track(&g, kind, 60.0)));
    let t = g.towers.iter().position(|t| t.sub.is_none()).unwrap();
    if mode != TargetMode::First { g.set_target(t, mode); }
    g.step();
    assert!(g.sandbox_spawn("Red", false, false, false, 4, 0.25));
    for _ in 0..600 { g.step(); }
    let s = state(&g, "m:s");
    assert!(s.contains("\"next\": ") && !s.contains("again") && has(&g, "m:s", "player: 0") && has(&g, "m:s", "path: 0"), "{s}");
    let gap: i64 = s.split("\"gap\": ").nth(1).unwrap().split([',', '}']).next().unwrap().trim().parse().unwrap();
    assert!((1..30).contains(&gap), "the cooldown was given back: {gap} ticks ({s})");
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_before_fire_skip_takes_the_next_candidate() { skip_next("DartMonkey", TargetMode::First); }
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_before_fire_skip_last_strong_close_and_a_sniper() {
    for mode in [TargetMode::Last, TargetMode::Strong, TargetMode::Close] { skip_next("DartMonkey", mode); }
    skip_next("SniperMonkey", TargetMode::First);
    skip_next("SniperMonkey", TargetMode::Strong);
}
#[test]
fn mod_versus_docs_sample_compiles() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../website/build_docs.py")).unwrap();
    let rhai_src = src.split("VERSUS_RHAI = \"\"\"").nth(1).unwrap().split("\"\"\"").next().unwrap();
    rhai(rhai_src).validate().unwrap();
    let end_src = src.split("VERSUS_END_RHAI = \"\"\"").nth(1).unwrap().split("\"\"\"").next().unwrap();
    rhai(end_src).validate().unwrap();
}

/// `target: <ref>` aims the emission at that bloon: the dart leaves towards the last Red, not
/// the first.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_before_fire_target_override() {
    let script = r#"
fn before_fire(ctx) {
    if ctx.event.target == () || this.done != () { return #{}; }
    let all = query_bloons(0, 64);
    let last = all[all.len() - 1];
    this.done = true;
    this.want = bloon_ref(last.id);
    #{target: bloon_ref(last.id)}
}"#;
    let mut g = dart_and_reds(vec![rhai(script)], 4);
    let mut seen = None;
    for _ in 0..600 {
        g.step();
        if seen.is_none() && state(&g, "m:s").contains("done") {
            let want = state(&g, "m:s").split("\"want\": ").nth(1).unwrap().split([',', '}']).next().unwrap().trim().parse::<i64>().unwrap();
            let id = crate::mod_refs::split(want).unwrap().1;
            let b = g.bloons.iter().find(|b| b.id == id).map(|b| b.pos);
            let p = g.projectiles.iter().last().map(|p| (p.pos, p.vel));
            seen = Some((b, p));
            break;
        }
    }
    let (Some(b), Some((pos, vel))) = seen.unwrap() else { panic!("no dart / bloon") };
    let (to, v) = ([b[0] - pos[0], b[1] - pos[1]], vel);
    let cos = (to[0] * v[0] + to[1] * v[1]) / (to[0].hypot(to[1]) * v[0].hypot(v[1]));
    assert!(cos > 0.9, "the dart heads for the chosen bloon (cos {cos})");
}

/// Wasm (`decide` 8): a tower whose every target is skipped passes over each bloon once (the
/// list holds them while they live) and then has nothing to shoot; co-op peers agree.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_before_fire_skip_everything_wasm_coop() {
    let text = r#"(module
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (import "rtd6" "decide" (func $decide (param i32 f64)))
        (memory (export "memory") 1)
        (func (export "before_fire")
            (if (f64.ne (call $num (i32.const 100)) (f64.const 0)) (then (call $decide (i32.const 8) (f64.const 1))))))"#;
    let make = || {
        let (mut g, mut r) = coop(vec![wasm(text)]);
        let at = near_track(&g, "DartMonkey", 60.0);
        let mut f = Frames::new();
        r.apply(&mut g, &f.of(vec![(1, Action::Place { kind: "DartMonkey".into(), at })])).unwrap();
        assert!(g.sandbox_spawn("Red", false, false, false, 4, 0.25));
        (g, r, f)
    };
    let ((mut ga, mut ra, mut fa), (mut gb, mut rb, _)) = (make(), make());
    for _ in 0..40 {
        let fr = fa.of(vec![]);
        ra.apply(&mut ga, &fr).unwrap();
        rb.apply(&mut gb, &fr).unwrap();
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    assert_eq!(ga.popped, 0);
    let skipped: usize = ga.mod_skips.values().map(Vec::len).sum();
    assert_eq!(skipped, ga.bloons.len().min(4), "{:?}", ga.mod_skips);
}

// ---- 6. before_ability, before_round_start ----

/// A Dart Monkey 0-4-0 (Super Monkey Fan Club) whose ability is ready, owned by player 1, with a
/// round running.
fn fan_club(scripts: Vec<Definition>) -> (Game, Replica, u64, String) {
    let (mut g, mut r) = coop(scripts);
    let at = near_track(&g, "DartMonkey", 60.0);
    let mut f = Frames::new();
    r.apply(&mut g, &f.of(vec![(1, Action::Place { kind: "DartMonkey".into(), at })])).unwrap();
    let t = g.towers.iter().position(|t| t.sub.is_none()).unwrap();
    if let Some(w) = &mut g.coop_wallets { w.balances = [1e6; 4]; }
    g.coop_restore_cash();
    for _ in 0..4 { assert!(g.upgrade(t, 1)); }
    for cd in g.towers[t].ability_cd.values_mut() { *cd = 0.0; }
    let name = g.tier(t).unwrap().abilities[0].name.clone();
    let id = g.towers[t].id;
    (g, r, id, name)
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_before_ability_cancels_a_players_ability() {
    let script = r#"fn before_ability(ctx) { this.who = ctx.event.player; this.ability = ctx.event.ability; this.tower = ctx.event.tower.id; #{cancel: this.allow == ()} }
fn on_round_end(ctx) { [] }"#;
    let (mut g, mut r, id, name) = fan_club(vec![rhai(script)]);
    let t = g.towers.iter().position(|t| t.id == id).unwrap();
    let action = r.ability(&g, 1, &name).unwrap();
    let mut f = Frames { n: 1, seq: [0, 1, 0, 0] };
    let fr = f.of(vec![(0, Action::StartRound), (1, action.clone())]);
    assert_eq!(r.apply(&mut g, &fr).unwrap(), vec![true, false], "cancelled");
    assert_eq!(g.towers[t].ability_cd[&name], 0.0);
    assert!(has(&g, "m:s", "who: 1") && has(&g, "m:s", &format!("tower: {id}")) && has(&g, "m:s", &format!("ability: {name:?}")));
    // Single player: the HUD's `player_ability`, then without a script's say.
    let (mut g, _, _, _) = fan_club(vec![rhai(script)]);
    g.coop_wallets = None;
    g.start_round();
    assert!(!g.player_ability(&name));
    assert!(has(&g, "m:s", "who: 0"));
    let (mut g, _, _, _) = fan_club(vec![]);
    g.coop_wallets = None;
    g.start_round();
    assert!(g.player_ability(&name));
}

#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_before_round_start_holds_the_round() {
    let script = r#"
fn before_round_start(ctx) { this.who = ctx.event.player; this.asked += 1; #{cancel: this.allowed == ()} }
fn on_match_start(ctx) { this.asked = 0; [] }
fn on_key(ctx) { this.allowed = true; [] }
"#;
    let make = || coop(vec![rhai(script)]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let mut f = Frames::new();
    let frames = [f.of(vec![]), f.of(vec![(1, Action::StartRound)]), f.of(vec![]), f.of(vec![])];
    for fr in &frames {
        assert_eq!(ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    assert!(!ga.round_active && ga.block_auto, "{} {} {}", ga.round_active, ga.block_auto, state(&ga, "m:s"));
    assert!(has(&ga, "m:s", "who: 1") && has(&ga, "m:s", "asked: 1"), "asked once, not every step");
    // Allowed: the next start by hand goes.
    ga.mod_input(0, &[rrbtd6_coop::InputEvent::Key { code: 2, action: 0, mods: 0 }], 0, None, &[]);
    ra.apply(&mut ga, &f.of(vec![(0, Action::StartRound)])).unwrap();
    assert!(ga.round_active && !ga.block_auto);
    assert!(has(&ga, "m:s", "who: 0") && has(&ga, "m:s", "asked: 2"));
}

// ---- Stage 2. Per-player widgets, popup and map pick ----

const PER_PLAYER: &str = r#"
fn on_match_start(ctx) {
    let b = #{name: "Root", active: true, children: []};
    [#{op: "ui", widget: #{id: "mine1", tree: b, actions: #{"": "press"}, player: 1}},
     #{op: "ui", widget: #{id: "all", tree: b, actions: #{"": "all"}}},
     #{op: "popup", title: "One", body: "for 1", player: 1},
     #{op: "pick_map", tag: "p1", prompt: "Pick", player: 1}]
}
fn press(ctx) { this.pressed = ctx.event.player; [] }
fn all(ctx) { this.all = ctx.event.player; [] }
fn on_map_pick(ctx) { this.picked = ctx.event.player; [] }
"#;

/// A widget, popup or map pick with `player` is shown to that player only; the lockstep refuses
/// another player's press of its buttons or answer to its pick (both peers alike); one without
/// `player` is everyone's, as before.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_per_player_widgets_popup_and_pick() {
    let make = || coop(vec![rhai(PER_PLAYER)]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let mut f = Frames::new();
    let ev = |e: &str| Action::ModEvent { owner: "m:s".into(), event: e.into() };
    let pick = || Action::ModPick { owner: "m:s".into(), tag: "p1".into(), at: [1.0, 2.0] };
    let frames = [f.of(vec![]), f.of(vec![(0, ev("press")), (0, ev("all")), (0, pick())]), f.of(vec![(1, ev("press")), (1, pick())])];
    let mut results = Vec::new();
    for fr in &frames {
        let (a, b) = (ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(a, b);
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
        results.push(a);
        if fr.number == 1 {
            let rt = &ga.mod_runtime;
            assert!(rt.popup_for(0).is_none() && rt.popup_for(1).is_some_and(|p| p.0 == "One"));
            assert!(rt.pick_for(0).is_none() && rt.pick_for(1).is_some_and(|p| p.tag == "p1"));
            let shown: Vec<(bool, bool)> = rt.widgets.iter().map(|w| (w.widget.shown_to(0), w.widget.shown_to(1))).collect();
            assert_eq!(shown, vec![(false, true), (true, true)]);
        }
    }
    assert_eq!(results[1], vec![false, true, false], "player 0 can't press player 1's widget or answer their pick");
    assert_eq!(results[2], vec![true, true]);
    assert!(has(&ga, "m:s", "pressed: 1") && has(&ga, "m:s", "all: 0") && has(&ga, "m:s", "picked: 1"));
    assert!(ga.mod_runtime.pick_for(1).is_none(), "answered");
    // Dismissing is local: player 1's OK leaves nothing for player 0 to see either way.
    ga.mod_runtime.dismiss_popup(1);
    assert!(ga.mod_runtime.popup_for(1).is_none());
}

/// A pick put away on the picker's own computer (Escape, or sent) is still accepted when it
/// arrives: the check uses what was asked, not what is shown.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_dismissed_pick_still_validates() {
    let (mut g, mut r) = coop(vec![rhai(PER_PLAYER)]);
    let mut f = Frames::new();
    r.apply(&mut g, &f.of(vec![])).unwrap();
    g.mod_cancel_pick(1);
    assert!(g.mod_runtime.pick_for(1).is_none());
    let res = r.apply(&mut g, &f.of(vec![(1, Action::ModPick { owner: "m:s".into(), tag: "p1".into(), at: [0.0, 0.0] })])).unwrap();
    assert_eq!(res, vec![true]);
    assert!(has(&g, "m:s", "picked: 1"));
}

// ---- Stage 2. end_match ----

/// `on_player_left` ends the match for the one left (what a host's quitting comes to as well: the
/// guest takes over and frames the old host's Leave, `match_flow` test
/// `another_player_takes_over_hosting_from_the_frames_it_has`). The match stops; Continue,
/// Restart and Freeplay are refused; both peers agree.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_end_match_on_player_left() {
    let script = r#"fn on_player_left(ctx) { [#{op: "end_match", winners: ctx.event.players}, #{op: "end_match", losers: ctx.event.players}] }"#;
    let make = || coop(vec![rhai(script)]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let mut f = Frames::new();
    let frames = [f.of(vec![(0, Action::StartRound)]), f.of(vec![(1, Action::Leave)]), f.of(vec![(0, Action::Continue), (0, Action::Freeplay), (0, Action::Restart)]), f.of(vec![])];
    let mut results = Vec::new();
    for fr in &frames {
        let (a, b) = (ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(a, b);
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
        results.push(a);
    }
    assert_eq!(ga.match_result, Some(0b01), "player 0 won; the second end_match is ignored");
    assert_eq!((ga.mod_won(0), ga.mod_won(1)), (Some(true), Some(false)));
    assert_eq!(results[2], vec![false, false, false]);
    let elapsed = ga.sim_elapsed;
    ra.apply(&mut ga, &f.of(vec![])).unwrap();
    assert_eq!(ga.sim_elapsed, elapsed, "stopped");
    assert!(!ga.continue_enabled());
    // A game nobody ended hashes as before (`mod_free_*` digests); an ended one differs.
    let (gc, rc) = coop(vec![]);
    let (gd, rd) = { let (mut g, r) = coop(vec![]); g.match_result = Some(1); (g, r) };
    assert_ne!(rc.digest(&gc), rd.digest(&gd));
}

/// Single player: `winners: [0]` is a win, `losers: [0]` or no list a loss; two fields at once
/// are refused (the script is disabled, nothing ends).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_end_match_single_player() {
    let run = |cmd: &str| {
        let mut g = game_with(vec![rhai(&format!("fn on_round_start(ctx) {{ [{cmd}] }}"))]);
        g.step();
        g.start_round();
        g.match_result
    };
    assert_eq!(run(r#"#{op: "end_match", winners: [0]}"#), Some(1));
    assert_eq!(run(r#"#{op: "end_match", winner: 0}"#), Some(1));
    assert_eq!(run(r#"#{op: "end_match", losers: [0]}"#), Some(0));
    assert_eq!(run(r#"#{op: "end_match"}"#), Some(0));
    assert_eq!(run(r#"#{op: "end_match", winner: 0, losers: [0]}"#), None);
    assert_eq!(run(r#"#{op: "end_match", winners: [1, 2]}"#), Some(0), "slots not in the match are left out");
    let mut g = game_with(vec![rhai(r#"fn on_round_start(ctx) { [#{op: "end_match", winners: [0]}] }"#)]);
    g.start_round();
    let round = g.round;
    g.start_freeplay();
    assert!(!g.freeplay && g.mod_won(0) == Some(true) && g.round == round);
}

// ---- Stage 2. place_tower for a player ----

/// `place_tower` with `player`: paid from that player's wallet and theirs, from another player's
/// action (that player's cash untouched) or from the step's own work; a player not in the match
/// gets nothing. Peers agree.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_place_tower_for_a_player() {
    let make = |a: [f32; 2], b: [f32; 2]| coop(vec![rhai(&format!(r#"
fn on_match_start(ctx) {{ [#{{op: "ui", widget: #{{id: "w", tree: #{{name: "B", active: true, children: []}}, actions: #{{"": "buy"}}}}}}] }}
fn buy(ctx) {{ [#{{op: "place_tower", tower: "DartMonkey", pos: [{}, {}], player: 1}}, #{{op: "place_tower", tower: "DartMonkey", pos: [0.0, 0.0], player: 3}}] }}
fn on_tick(ctx) {{ if ctx.tick == 3 {{ return [#{{op: "place_tower", tower: "DartMonkey", pos: [{}, {}], player: 0}}]; }} [] }}
"#, a[0], a[1], b[0], b[1]))]);
    let (probe, _) = coop(vec![]);
    let (a, b) = (spot(&probe, "DartMonkey", 0), spot(&probe, "DartMonkey", 3));
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(a, b), make(a, b));
    let before = wallets(&ga);
    let mut f = Frames::new();
    let frames = [f.of(vec![]), f.of(vec![(0, Action::ModEvent { owner: "m:s".into(), event: "buy".into() })]), f.of(vec![]), f.of(vec![]), f.of(vec![])];
    for fr in &frames {
        assert_eq!(ra.apply(&mut ga, fr).unwrap(), rb.apply(&mut gb, fr).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    let towers: Vec<(u64, [f32; 2], f64)> = ga.towers.iter().filter(|t| t.sub.is_none()).map(|t| (t.id, t.pos, t.invested)).collect();
    assert_eq!(towers.len(), 2, "{towers:?}");
    let by_pos = |p: [f32; 2]| towers.iter().find(|t| (t.1[0] - p[0]).abs() < 0.01 && (t.1[1] - p[1]).abs() < 0.01).unwrap();
    let (one, zero) = (by_pos(a), by_pos(b));
    assert!(ra.owns(1, one.0) && ra.owns(0, zero.0), "owned by the player named");
    let w = wallets(&ga);
    assert_eq!(w[1], before[1] - one.2, "player 1 paid for theirs");
    assert_eq!(w[0], before[0] - zero.2, "player 0 for theirs, not for the button's");
}

/// `upgrade_tower` with `player`: only that player's own tower, paid from their wallet, noted as
/// theirs (`on_tower_upgraded`); peers agree.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_upgrade_tower_for_a_player() {
    let make = |a: [f32; 2], b: [f32; 2]| coop(vec![rhai(&format!(r#"
fn on_tick(ctx) {{
    if ctx.tick == 2 {{ return [#{{op: "place_tower", tower: "DartMonkey", pos: [{}, {}], player: 1}}, #{{op: "place_tower", tower: "DartMonkey", pos: [{}, {}], player: 0}}]; }}
    if ctx.tick == 3 {{ let out = []; for t in query_towers(0, 10) {{ out.push(#{{op: "upgrade_tower", tower: t.id, path: 0, player: 1}}); }} return out; }}
    []
}}
fn on_tower_upgraded(ctx) {{ [#{{op: "lives", value: 100 + ctx.event.player}}] }}
"#, a[0], a[1], b[0], b[1]))]);
    let (probe, _) = coop(vec![]);
    let (a, b) = (spot(&probe, "DartMonkey", 0), spot(&probe, "DartMonkey", 3));
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(a, b), make(a, b));
    let mut f = Frames::new();
    let before = wallets(&ga);
    for _ in 0..6 {
        let fr = f.of(vec![]);
        assert_eq!(ra.apply(&mut ga, &fr).unwrap(), rb.apply(&mut gb, &fr).unwrap());
        assert_eq!(ra.digest(&ga), rb.digest(&gb));
    }
    let tiers = |p: [f32; 2]| ga.towers.iter().find(|t| t.sub.is_none() && (t.pos[0] - p[0]).abs() < 0.01 && (t.pos[1] - p[1]).abs() < 0.01).unwrap();
    let (one, zero) = (tiers(a), tiers(b));
    assert_eq!((one.tiers, zero.tiers), ([1, 0, 0], [0, 0, 0]), "player 1's own tower only");
    let after = wallets(&ga);
    assert!(one.invested > zero.invested);
    assert_eq!(before[1] - after[1], one.invested, "player 1 paid for their tower and its upgrade");
    assert_eq!(before[0] - after[0], zero.invested, "player 0 only for theirs");
    assert_eq!(ga.lives, 101.0, "noted as player 1's");
}

// ---- Stage 2. The example: tools/mod_examples/versus-lanes ----

/// Infernal (track 0 the top lane, track 1 the bottom one), two players.
fn infernal(scripts: Vec<Definition>) -> (Game, Replica) {
    let mut d: crate::data::GameData = serde_json::from_str(&original()).unwrap();
    d.mode = String::new();
    let mp = concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/maps/infernal/map.json");
    d.map = serde_json::from_str(&std::fs::read_to_string(mp).unwrap()).unwrap();
    two_players(d, scripts)
}
fn two_players(d: crate::data::GameData, scripts: Vec<Definition>) -> (Game, Replica) {
    let mut g = Game::new(d);
    g.cash = 4000.0;
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    let mut r = Replica::new(vec![0, 1]).unwrap();
    r.prepare(&mut g).unwrap();
    (g, r)
}
/// A Dart Monkey spot within `reach` of track `path` and nearer it than the other.
fn lane_spot(g: &Game, path: usize, reach: f32) -> [f32; 2] {
    let def = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
    (-40..=40).flat_map(|x| (-30..=30).map(move |z| [x as f32 * 4.0, z as f32 * 4.0]))
        .find(|&p| g.can_place(def, p) && g.mod_closest_track_point(p).is_some_and(|c| c.0 as usize == path && c.4 < reach)).expect("a spot by the lane")
}

/// The example's Rhai twin (the docs page shows it) in a co-op pair: each player's own panel,
/// native rounds held, placing only on your side, sends onto the other lane, faked lives and
/// `end_match` for the player whose lives run out; the peers agree throughout.
fn versus_lanes(script: Definition) {
    versus_lanes_on(script, infernal, true);
}
/// `arena(scripts)`: a two-player game on the map under test with those scripts. `real`: the
/// game's own towers are there (the stand-in data's dart has no attack).
fn versus_lanes_on(script: Definition, arena: impl Fn(Vec<Definition>) -> (Game, Replica), real: bool) {
    let make = || arena(vec![script.clone()]);
    let ((mut ga, mut ra), (mut gb, mut rb)) = (make(), make());
    let mut f = Frames::new();
    let mut run = |ga: &mut Game, gb: &mut Game, acts: Vec<(u8, Action)>| {
        let fr = f.of(acts);
        let (a, b) = (ra.apply(ga, &fr).unwrap(), rb.apply(gb, &fr).unwrap());
        assert_eq!(a, b);
        if fr.number % 200 == 0 || !a.is_empty() { assert_eq!(ra.digest(ga), rb.digest(gb), "frame {}", fr.number); }
        a
    };
    run(&mut ga, &mut gb, vec![]);
    let panels: Vec<Option<u8>> = ga.mod_runtime.widgets.iter().map(|w| w.widget.player).collect();
    assert_eq!(panels, vec![None, None, Some(0), Some(0), Some(1), Some(1)]);
    let ids = |slot| ga.mod_runtime.widgets.iter()
        .filter(|w|w.widget.bloon_tray && w.widget.shown_to(slot))
        .map(|w|w.widget.id.as_str()).collect::<Vec<_>>();
    assert_eq!(ids(0),["sends","send0"]);
    assert_eq!(ids(1),["sends","send1"]);
    let mut ui = crate::mod_ui::ModUi::load(std::path::Path::new("missing-test-prefabs"));
    ui.sync(&ga,None,0);
    assert!(ui.uses_tray());
    assert_eq!(ui.hidden_readouts(&ga),(true,true));
    ui.set_tray_open(true);
    ui.sync(&ga,None,0);
    assert!(!ui.modal());
    assert_eq!(ui.hidden_readouts(&ga),(true,true));
    ui.set_tray_open(false);
    ui.sync(&ga,None,0);
    assert!(ui.uses_tray() && !ui.modal());
    let grid = &ga.mod_runtime.widgets[0].widget.tree["children"];
    assert_eq!(grid.as_array().unwrap().len(), 6);
    assert_eq!(grid[0]["children"][0]["comps"][0]["sprite"], "Bloons/Red");
    assert!(ga.mod_runtime.widgets[1].widget.hide_lives && ga.mod_runtime.widgets[1].widget.hide_round);
    let (mine, theirs) = (lane_spot(&ga, 0, 30.0), lane_spot(&ga, 1, 30.0));
    let place = |at| Action::Place { kind: "DartMonkey".into(), at };
    // (Control: without the mod player 0 may build at `theirs`, so the refusal below is the mod's.)
    let (mut gc, mut rc) = arena(vec![]);
    assert_eq!(rc.apply(&mut gc, &Frames::new().of(vec![(0, place(theirs))])).unwrap(), vec![true]);
    let lives = ga.lives;
    let send = |e: &str| Action::ModEvent { owner: script.id.clone(), event: e.into() };
    assert_eq!(run(&mut ga, &mut gb, vec![(1, Action::StartRound), (0, place(theirs)), (0, place(mine))]), vec![true, false, true],
        "rounds held; player 0 places on their own side only");
    assert!(!ga.round_active);
    let before = wallets(&ga);
    // Pinks are locked until three waves have gone (the press is accepted and does nothing);
    // 13 sends of 8 Reds are more than player 1's 100 lives.
    let mut sends = vec![(0, send("send_pink"))];
    sends.extend((0..13).map(|_| (0, send("send_red"))));
    sends.push((1, send("send_blue")));
    assert_eq!(run(&mut ga, &mut gb, sends), vec![true; 15]);
    assert_eq!(wallets(&ga)[0], before[0] - 13.0 * 25.0);
    assert_eq!(wallets(&ga)[1], before[1] - 40.0);
    assert!(ga.mod_runtime.popup_for(0).is_none());
    assert!(panel_text(&ga,0).contains("P1  Top lane") && panel_text(&ga,1).contains("P2  Bottom lane"));
    let mut on_track = [false; 2];
    for _ in 0..6000 {
        run(&mut ga, &mut gb, vec![]);
        for b in &ga.bloons { on_track[b.path as usize % 2] = true; }
        if ga.match_result.is_some() { break; }
    }
    assert_eq!(ga.match_result, Some(0b01), "player 1's lives ran out: {}", state(&ga, &script.id));
    assert_eq!(ga.lives, lives, "the shared lives aren't used (before_leak cancels)");
    assert!(on_track[0] && on_track[1]);
    if real { assert!(ga.towers.iter().any(|t| t.pops > 0), "player 0's dart pops on its lane (no round running)"); }
    assert_eq!(ra.digest(&ga), rb.digest(&gb));
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_lanes_example_rhai() {
    let source = include_str!("../../../tools/mod_examples/versus-lanes/lanes.rhai");
    versus_lanes(Definition { id: "versus-lanes:lanes".into(), tick_interval: 60, ..rhai(source) });
}
/// The Wasm twin (`src/lib.rs`), when built (`cargo build --release --target
/// wasm32-unknown-unknown` there, then `modsdk.py build`).
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn mod_versus_lanes_example_wasm() {
    let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/versus-lanes"));
    // (Built, not skipped: a skip once hid the SDK dropping the send panels.)
    let build = "build tools/mod_examples/versus-lanes first (cargo build --release --target wasm32-unknown-unknown, then modsdk.py build: see its mod.py)";
    let (manifest, module) = (std::fs::read(dir.join("out/mod.json")).expect(build), std::fs::read(dir.join("out/assets/scripts/lanes.wasm")).expect(build));
    let m = crate::modding::Manifest::parse(&manifest).unwrap();
    let json = crate::modding::content::compile(&original(), &[&m]).unwrap();
    let mut d: crate::data::GameData = serde_json::from_str(&json).unwrap();
    let mut s = d.mod_scripts.remove(0);
    s.bytes = std::sync::Arc::new(module);
    assert_eq!((s.id.as_str(), s.api, s.tick_interval), ("versus-lanes:lanes", 2, 60));
    versus_lanes(s);
}

// ---- Twin Lanes: the example's own map ----

/// The built example installed the way a player has it (`mods/versus-lanes`: its manifest from
/// out/, its assets/ folder) under a temporary root with the mod enabled; `preview` false leaves
/// the map's preview.png out.
fn twin_root(tag: &str, preview: bool) -> std::path::PathBuf {
    let src = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/versus-lanes"));
    let build = "build tools/mod_examples/versus-lanes first (sh tools/mod_examples/build_all.sh versus-lanes)";
    let top = std::env::temp_dir().join(format!("rrbtd6-twin-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let (root, mods) = (top.join("local_extracted"), top.join("mods/versus-lanes"));
    for dir in [root.clone(), mods.join("assets/twin-lanes"), mods.join("assets/scripts")] { std::fs::create_dir_all(dir).unwrap(); }
    std::fs::copy(src.join("out/mod.json"), mods.join("mod.json")).expect(build);
    std::fs::copy(src.join("out/assets/scripts/lanes.wasm"), mods.join("assets/scripts/lanes.wasm")).expect(build);
    for f in ["meta.json", "verts.bin", "idx.bin", "preview.png"] {
        if f != "preview.png" || preview { std::fs::copy(src.join("assets/twin-lanes").join(f), mods.join("assets/twin-lanes").join(f)).expect(build); }
    }
    std::fs::write(root.join("settings.json"), r#"{"mods":["versus-lanes"]}"#).unwrap();
    root
}
const TWIN: &str = "versus-lanes-twin-lanes";
/// The game data the frontend builds for Twin Lanes (`game_data`: the mod's content, its map, its
/// module loaded from the mods folder), no mode, optionally without the mod's scripts.
fn twin_data(root: &std::path::Path, scripts: bool) -> crate::data::GameData {
    let mut d = crate::game_data(root, &original(), None, TWIN, true);
    assert!(d.mod_maps.contains_key(TWIN) && d.map.terrain.is_some(), "the mod's map is the game's map");
    d.mode = String::new();
    if !scripts { d.mod_scripts.clear(); }
    d
}

#[test]
fn twin_lanes_registers_validates_and_needs_its_model() {
    let root = twin_root("catalog", true);
    let maps = crate::mod_maps::catalog(&root);
    let def = maps.get(TWIN).expect("Twin Lanes is in the map list");
    assert_eq!((def.name.as_str(), def.difficulty, def.model.as_str()), ("Twin Lanes", 0, "mod:versus-lanes/twin-lanes"));
    def.validate().unwrap();
    assert!(crate::mod_maps::terrain_file(&root, TWIN).is_file(), "preview.png is the terrain picture");
    assert!(crate::mod_maps::model_dir(&root, TWIN).join("meta.json").is_file());
    let manifest = std::fs::read_to_string(root.parent().unwrap().join("mods/versus-lanes/mod.json")).unwrap();
    assert!(manifest.contains("Party Parade") && manifest.contains("Twin Lanes"), "the mod's description says where to play it");
    assert!(crate::mod_maps::catalog(&twin_root("nopreview", false)).is_empty(), "a map without its preview.png is left out");
}

/// Two tracks; each side of the arena is nearer its own lane; the middle strip and the tracks
/// hold no tower.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn twin_lanes_geometry_and_placement() {
    let root = twin_root("geometry", true);
    let g = Game::new(twin_data(&root, false));
    assert_eq!(g.tracks.len(), 2, "two active tracks");
    assert_eq!(g.bounds, ([-150.0, -116.0], [150.0, 116.0]));
    let def = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
    let mut sides = [0u32; 2];
    for x in -50..=50 { for y in -38..=38 {
        let p = [x as f32 * 3.0, y as f32 * 3.0];
        if g.can_place(def, p) {
            let lane = g.mod_closest_track_point(p).unwrap().0 as usize;
            assert_eq!(lane, usize::from(p[1] < 0.0), "{p:?} is on lane {lane}'s side");
            sides[lane] += 1;
        }
    } }
    assert!(sides[0] > 1000 && sides[0] == sides[1], "roomy, equal sides: {sides:?}");
    assert!(!g.can_place(def, [0.0, 0.0]) && !g.can_place(def, [40.0, 6.0]), "the middle strip is unplaceable");
    for t in 0..2 {
        for at in g.tracks[t].pts.iter().step_by(10).filter(|p| p[0].abs() < 140.0) {
            assert!(!g.can_place(def, *at), "track {t} at {at:?}");
        }
    }
    let length = |t: usize| *g.tracks[t].cum.last().unwrap();
    assert!(length(0) > 300.0 && (length(0) - length(1)).abs() < 1.0, "equal lanes: {} {}", length(0), length(1));
}

/// The example's Wasm module on its own map, installed from the built mod: the same match as on
/// Infernal (panels, own-side placing, sends, faked lives, `end_match`), the peers agreeing.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn twin_lanes_plays_the_versus_match() {
    let root = twin_root("play", true);
    let script = twin_data(&root, true).mod_scripts.remove(0);
    assert_eq!(script.id, "versus-lanes:lanes");
    assert!(!script.bytes.is_empty(), "the module loaded from the mods folder");
    versus_lanes_on(script, |scripts| two_players(twin_data(&root, false), scripts), true);
}

// ---- The example without the game's data: made-up bloons and a dart on Twin Lanes ----

/// Stand-in game data (nothing from the game): the bloons the example spawns, each popping into
/// the next, a Dart Monkey that can be placed and does nothing, and the Twin Lanes map.
fn stand_in() -> crate::data::GameData { stand_in_leaking(1.0) }
/// `leak`: each bloon's leak damage is its rank times this (0: no one ever loses a life).
fn stand_in_leaking(leak: f32) -> crate::data::GameData {
    let chain = ["Red", "Blue", "Green", "Yellow", "Pink", "Black", "White", "Zebra", "Lead", "Rainbow", "Ceramic", "Moab"];
    let mut bloons = serde_json::Map::new();
    for (i, name) in chain.iter().enumerate() {
        let children: Vec<&str> = if i == 0 { vec![] } else { vec![chain[i - 1]] };
        let def = serde_json::json!({"speed": 25.0, "maxHealth": 1, "radius": 4.0, "leakDamage": (i + 1) as f32 * leak, "children": children});
        for suffix in ["", "Camo", "Regrow", "Fortified"] { bloons.insert(format!("{name}{suffix}"), def.clone()); }
    }
    let map: serde_json::Value = serde_json::from_str(include_str!("../../../tools/mod_examples/versus-lanes/map/twin-lanes.json")).unwrap();
    let d = serde_json::json!({"start": {"cash": 650.0, "lives": 150.0}, "bloons": bloons,
        "towers": {"DartMonkey": {"cost": 200.0, "range": 32.0, "radius": 6.0, "icon": ""}},
        "shop": [{"id": "DartMonkey", "cost": 200.0, "set": 1, "hero": false, "icon": null}],
        "rounds": [[{"bloon": "Red", "count": 1, "start": 0.0, "duration": 0.0}]], "map": map});
    let mut d: crate::data::GameData = serde_json::from_value(d).unwrap();
    d.mode = String::new();
    d
}
fn stand_in_pair(scripts: Vec<Definition>) -> (Game, Replica) { two_players(stand_in(), scripts) }
fn lanes_rhai() -> Definition {
    Definition { id: "versus-lanes:lanes".into(), tick_interval: 60, ..rhai(include_str!("../../../tools/mod_examples/versus-lanes/lanes.rhai")) }
}
/// The built Wasm twin (`tools/mod_examples/build_all` versus-lanes first).
fn lanes_wasm() -> Definition {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/versus-lanes/out/assets/scripts/lanes.wasm");
    let module = std::fs::read(file).expect("build tools/mod_examples/versus-lanes first (tools/mod_examples/build_all versus-lanes)");
    Definition { present: Default::default(), api: 2, id: "versus-lanes:lanes".into(), source: String::new(), tick_interval: 60, module: String::new(),
        digest: String::new(), bytes: std::sync::Arc::new(module) }
}
/// The same match as with the game's data (panels, own-side placing, sends, faked lives,
/// `end_match`), on the stand-in data, so it runs where the game's data isn't.
#[test]
fn versus_lanes_match_on_stand_in_data_rhai() { versus_lanes_on(lanes_rhai(), stand_in_pair, false); }
#[test]
fn versus_lanes_match_on_stand_in_data_wasm() { versus_lanes_on(lanes_wasm(), stand_in_pair, false); }

/// What a player's panel says (every text in its tree).
fn panel_text(g: &Game, player: u8) -> String {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(m) => { if let Some(t) = m.get("m_text").and_then(|t| t.as_str()) { out.push(t.to_owned()); } m.values().for_each(|c| walk(c, out)); }
            serde_json::Value::Array(a) => a.iter().for_each(|c| walk(c, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for w in g.mod_runtime.widgets.iter().filter(|w| w.widget.shown_to(player)) {
        walk(&w.widget.tree, &mut out);
    }
    out.join(" | ")
}
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn party_parade_send_only_damages_the_opposing_lane() {
    for script in [lanes_wasm(), lanes_rhai()] {
        let mut d: crate::data::GameData = serde_json::from_str(&original()).unwrap();
        d.mode = String::new();
        d.map = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"),
            "/../local_extracted/maps/partyparade/map.json")).unwrap()).unwrap();
        let (mut g,mut r) = two_players(d,vec![script.clone()]);
        let mut f=Frames::new();
        r.apply(&mut g,&f.of(vec![])).unwrap();
        let shared=g.lives;
        r.apply(&mut g,&f.of(vec![(0,Action::ModEvent{owner:script.id.clone(),event:"send_red".into()})])).unwrap();
        for _ in 0..800 {
            r.apply(&mut g,&f.of(vec![])).unwrap();
            if panel_text(&g,1).contains("P2  Right lane | Lives 92") {break;}
        }
        let panel=panel_text(&g,1);
        assert!(panel.contains("P2  Right lane | Lives 92") && panel.contains("P1  Left lane | Lives 100"),"{panel}");
        assert_eq!(g.lives,shared);
    }
}

/// A longer match on the stand-in data: the panel's lines, the note after a refused placement,
/// sends unlocking with the waves, income raised by a send, and the end. Returns what the two
/// twins must agree on: the wallets and lives along the way and how it ended.
fn versus_lanes_rules(script: Definition) -> Vec<String> {
    let (mut g, mut r) = stand_in_pair(vec![script.clone()]);
    let mut f = Frames::new();
    let mut log = Vec::new();
    let send = |e: &str| Action::ModEvent { owner: script.id.clone(), event: e.into() };
    let frames = std::cell::Cell::new(0u64);
    let mut run = |g: &mut Game, acts: Vec<(u8, Action)>| { frames.set(frames.get() + 1); r.apply(g, &f.of(acts)).unwrap() };
    // One second in (ten frames): the panel.
    for _ in 0..10 { run(&mut g, vec![]); }
    let (top, bottom) = (panel_text(&g, 0), panel_text(&g, 1));
    for part in ["Top lane | Lives 100", "+$60 / 6s", "Wave 1 in 19 s: 12 Red", "x8 | $25", "x6 | W3", "x6 | W4"] {
        assert!(top.contains(part), "{part} in {top}");
    }
    assert!(bottom.contains("Bottom lane | Lives 100"), "{bottom}");
    // A placement on the other side is refused and the panel says why, for a few seconds.
    let theirs = lane_spot(&g, 1, 30.0);
    assert_eq!(run(&mut g, vec![(0, Action::Place { kind: "DartMonkey".into(), at: theirs })]), vec![false]);
    for _ in 0..10 { run(&mut g, vec![]); }
    assert!(panel_text(&g, 0).contains("Build on your own side") && !panel_text(&g, 1).contains("Build on your own side"));
    for _ in 0..50 { run(&mut g, vec![]); }
    assert!(!panel_text(&g, 0).contains("Build on your own side"), "the note goes away");
    // Income: $60 each at 6 s (the wallets start with half the 4000 each).
    log.push(format!("{:?}", wallets(&g)));
    assert_eq!(wallets(&g), [2060.0, 2060.0, 0.0, 0.0]);
    // Locked until three waves have gone (60 s): the press does nothing.
    let before = wallets(&g);
    assert_eq!(run(&mut g, vec![(0, send("send_pink")), (1, send("send_moab"))]), vec![true, false]);
    assert_eq!(wallets(&g), before);
    while g.mod_runtime.widgets.is_empty() || !panel_text(&g, 0).contains("Wave 4 in 19 s: 12 Yellow") { run(&mut g, vec![]); assert!(frames.get() < 4000, "{}", panel_text(&g, 0)); }
    let open = panel_text(&g, 0);
    assert!(open.contains("x6 | $150") && open.contains("x4 | W5"), "{open}");
    let before = wallets(&g);
    assert_eq!(run(&mut g, vec![(0, send("send_pink"))]), vec![true]);
    assert_eq!(wallets(&g)[0], before[0] - 150.0);
    assert!(panel_text(&g, 0).contains("+$67 / 6s") && panel_text(&g, 1).contains("+$60 / 6s"));
    log.push(format!("{:?}", wallets(&g)));
    // No one defends: the waves leak on both lanes, the Pinks only on player 1's, who loses.
    while g.match_result.is_none() { run(&mut g, vec![]); assert!(frames.get() < 8000, "{}", state(&g, &script.id)); }
    assert_eq!(g.match_result, Some(0b01));
    assert_eq!(g.lives, 150.0, "the shared lives aren't used");
    let end = panel_text(&g, 1);
    assert!(end.contains("Bottom lane | Lives 0"), "a lost player's lives show as 0: {end}");
    log.push(format!("{} {:?} {end}", frames.get(), wallets(&g)));
    log
}
#[test]
fn versus_lanes_rules_on_stand_in_data() {
    let (rhai, wasm) = (versus_lanes_rules(lanes_rhai()), versus_lanes_rules(lanes_wasm()));
    assert_eq!(rhai, wasm, "the twins play the same match");
}
/// Everyone out in the same second: the most lives left wins; level, no one does.
#[test]
fn versus_lanes_waves_and_a_tie_on_stand_in_data() {
    for script in [lanes_rhai(), lanes_wasm()] {
        let (mut g, mut r) = stand_in_pair(vec![script.clone()]);
        let mut f = Frames::new();
        while g.match_result.is_none() { r.apply(&mut g, &f.of(vec![])).unwrap(); assert!(f.n < 8000, "{}", state(&g, &script.id)); }
        assert_eq!(g.match_result, Some(0), "no one defends, no one sends: a draw");
    }
}

/// With harmless bloons the match goes on: every wave of the list and past it (the regrow and
/// camo waves spawn, the endless ones grow), every send unlocks, a MOAB send goes through, and
/// neither twin is stopped for its budget on the way.
#[test]
fn versus_lanes_late_waves_on_stand_in_data() {
    let play = |script: Definition| {
        let (mut g, mut r) = two_players(stand_in_leaking(0.0), vec![script.clone()]);
        let mut f = Frames::new();
        let mut waves: Vec<String> = Vec::new();
        let (mut camo, mut regrow) = (false, false);
        for _ in 0..4050 {
            r.apply(&mut g, &f.of(vec![])).unwrap();
            let line = panel_text(&g, 0).split(" | ").find_map(|text| text.split_once(" s: ").map(|(_, wave)| wave.to_owned())).unwrap();
            if waves.last() != Some(&line) { waves.push(line); }
            camo |= g.bloons.iter().any(|b| b.kind == g.by_name["PinkCamo"]);
            regrow |= g.bloons.iter().any(|b| b.kind == g.by_name["RainbowRegrow"]);
        }
        assert!(camo && regrow, "the camo and regrow waves spawned their variants");
        assert_eq!(waves[11..20], ["1 MOAB", "16 Regrow Rainbow", "10 Camo Pink", "14 Ceramic", "2 MOAB", "16 Ceramic", "3 MOAB", "20 Ceramic", "4 MOAB"]);
        let panel = panel_text(&g, 0);
        assert!(panel.contains("Wave 21 in") && panel.contains("x1 | $1500") && !panel.contains("x1 | W14"), "{panel}");
        assert!(!panel.contains("x8 | $25 |") && panel.contains("x1 | $2800"),"{panel}");
        let before = wallets(&g);
        assert_eq!(r.apply(&mut g, &f.of(vec![(1, Action::ModEvent { owner: script.id.clone(), event: "send_red".into() })])).unwrap(),vec![false]);
        assert_eq!(wallets(&g),before,"a retired send cannot be bought");
        assert_eq!(r.apply(&mut g, &f.of(vec![(1, Action::ModEvent { owner: script.id.clone(), event: "send_moab".into() })])).unwrap(), vec![true]);
        assert_eq!(wallets(&g)[1], before[1] - 1500.0);
        assert!(g.bloons.iter().any(|b| b.kind == g.by_name["Moab"] && b.path == 0), "player 1's MOAB is on player 0's lane");
        assert!(g.match_result.is_none());
        (waves, wallets(&g))
    };
    assert_eq!(play(lanes_rhai()), play(lanes_wasm()));
}

/// The extras: a wave with no leak pays a bonus, a camo send arrives as camo bloons and warns
/// the player it is coming for, lives can be bought (dearer each time), and the panel keeps the
/// result when the match is over. Both twins the same.
#[test]
fn versus_lanes_extras_on_stand_in_data() {
    let play = |script: Definition| {
        let event = |name: &str| Action::ModEvent { owner: script.id.clone(), event: name.into() };
        let mut log: Vec<String> = Vec::new();
        // Harmless bloons: nobody leaks, so every wave pays its bonus.
        let (mut g, mut r) = two_players(stand_in_leaking(0.0), vec![script.clone()]);
        let mut f = Frames::new();
        for _ in 0..400 { r.apply(&mut g, &f.of(vec![])).unwrap(); }
        assert!(panel_text(&g, 0).contains("No leaks last wave: +$30"), "{}", panel_text(&g, 0));
        assert_eq!(wallets(&g)[..2], [2390.0, 2390.0], "six incomes of $60 and the $30 bonus");
        for _ in 0..400 { r.apply(&mut g, &f.of(vec![])).unwrap(); }
        // Four waves gone: the camo send is open. Player 0 sends it at player 1's lane.
        let before = wallets(&g);
        assert_eq!(r.apply(&mut g, &f.of(vec![(0, event("send_camo_green")), (0, event("send_fort_moab"))])).unwrap(), vec![true, false]);
        for _ in 0..3 { r.apply(&mut g, &f.of(vec![])).unwrap(); }
        assert_eq!(wallets(&g)[0], before[0] - 130.0, "the camo send is paid for, the locked fortified MOAB isn't sent");
        assert!(g.bloons.iter().any(|b| b.kind == g.by_name["GreenCamo"] && b.path == 1), "camo bloons on player 1's lane");
        assert!(!g.bloons.iter().any(|b| b.kind == g.by_name["GreenCamo"] && b.path == 0));
        assert!(panel_text(&g, 1).contains("Incoming: 6 Camo Green"), "{}", panel_text(&g, 1));
        assert!(panel_text(&g, 0).contains("+$64 / 6s") && !panel_text(&g, 0).contains("x1 | W14"), "{}", panel_text(&g, 0));
        // Player 1 buys lives twice: $400, then $600.
        let before = wallets(&g);
        r.apply(&mut g, &f.of(vec![(1, event("buy_lives"))])).unwrap();
        r.apply(&mut g, &f.of(vec![(1, event("buy_lives"))])).unwrap();
        r.apply(&mut g, &f.of(vec![])).unwrap();
        let panel = panel_text(&g, 1);
        assert_eq!(wallets(&g)[1], before[1] - 1000.0);
        assert!(panel.contains("Top lane | Lives 100 | P2  Bottom lane | Lives 120") && panel.contains("+10 lives $800") && panel.contains(" | +10 lives"), "{panel}");
        assert!(panel_text(&g, 0).contains("Top lane | Lives 100 | P2  Bottom lane | Lives 120") && panel_text(&g, 0).contains("+10 lives $400"));
        log.push(panel_text(&g, 0));
        log.push(panel);
        // Real leaks: the player who bought lives outlasts the other, and the panels say so.
        let (mut g, mut r) = two_players(stand_in(), vec![script.clone()]);
        let mut f = Frames::new();
        for _ in 0..20 { r.apply(&mut g, &f.of(vec![])).unwrap(); }
        assert_eq!(r.apply(&mut g, &f.of(vec![(0, event("buy_lives"))])).unwrap(), vec![true]);
        for _ in 0..6000 { if g.match_result.is_some() { break; } r.apply(&mut g, &f.of(vec![])).unwrap(); }
        assert!(g.match_result.is_some(), "the match ended");
        let (won, lost) = (panel_text(&g, 0), panel_text(&g, 1));
        assert!(won.contains("You win!") && lost.contains("You lose") && lost.contains("Lives 0"), "{won}\n{lost}");
        assert!(!won.contains("Wave ") && won.contains("Leaked"), "{won}");
        log.push(won);
        log.push(lost);
        log
    };
    assert_eq!(play(lanes_rhai()), play(lanes_wasm()));
}

//! Mod engine benchmark (the same file in both trees compared): whole simulation steps with and
//! without mods. `cargo test --release mod_bench -- --ignored --nocapture`.
use super::tests_support::{game, place_near};
use super::*;
use crate::coop_game::Replica;
use crate::mod_runtime::{Definition, Runtime};

const STEPS: usize = 3000;
const RUNS: usize = 5;

fn root() -> std::path::PathBuf { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..") }
fn wasm(example: &str, file: &str, id: &str) -> Definition {
    let p = root().join(format!("tools/mod_examples/{example}/target/wasm32-unknown-unknown/release/{file}.wasm"));
    Definition { present: Default::default(), api: 2, id: id.into(), source: String::new(), tick_interval: 1, module: String::new(), digest: String::new(),
        bytes: std::sync::Arc::new(std::fs::read(&p).unwrap_or_else(|_| panic!("build {}", p.display()))) }
}
fn rhai(file: &str, id: &str) -> Definition {
    Definition { present: Default::default(), api: 2, id: id.into(), source: std::fs::read_to_string(root().join(file)).unwrap(), tick_interval: 1,
        module: String::new(), digest: String::new(), bytes: Default::default() }
}
/// The default map, three Dart Monkeys (one upgraded), rounds started as they end.
fn darts(scripts: Vec<Definition>) -> Game {
    let mut g = game();
    g.freeplay_seed = 1;
    g.cash = 1e7;
    g.mod_runtime = Runtime::new(scripts);
    let dart = g.tower_defs.iter().position(|(id, _)| id == "DartMonkey").unwrap();
    let start = g.mod_track_info(0).unwrap().1;
    for k in 0..3 { let t = place_near(&mut g, dart, start + 60.0 + 120.0 * k as f32); if k == 0 { g.upgrade(t, 0); g.upgrade(t, 0); } }
    g
}
/// Infernal, two co-op players (the versus example's setting).
fn infernal(scripts: Vec<Definition>) -> Game {
    let text = std::fs::read_to_string(root().join("local_extracted/game/game.json")).unwrap();
    let mut d: crate::data::GameData = serde_json::from_str(&text).unwrap();
    d.mode = String::new();
    d.map = serde_json::from_str(&std::fs::read_to_string(root().join("local_extracted/maps/infernal/map.json")).unwrap()).unwrap();
    let mut g = Game::new(d);
    g.cash = 4000.0;
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    Replica::new(vec![0, 1]).unwrap().prepare(&mut g).unwrap();
    g
}
/// Best of `RUNS` fresh games: ns per step, and the end state (to check both trees agree).
fn time(make: &dyn Fn() -> Game, rounds: bool) -> (f64, String) {
    let mut best = f64::MAX;
    let mut end = String::new();
    for _ in 0..RUNS {
        let mut g = make();
        let t = std::time::Instant::now();
        for _ in 0..STEPS {
            if rounds && !g.round_active && !g.game_over { g.start_round(); }
            g.step();
        }
        best = best.min(t.elapsed().as_nanos() as f64 / STEPS as f64);
        end = format!("round {} cash {:.0} lives {:.0} popped {} bloons {} towers {} widgets {} active {}", g.round, g.cash, g.lives, g.popped,
            g.bloons.len(), g.towers.len(), g.mod_runtime.widgets.len(), g.mod_runtime.loaded() && g.mod_runtime.active());
    }
    (best, end)
}

#[test]
#[ignore = "benchmark; needs extracted game data and the examples built"]
fn mod_bench() {
    let cases: Vec<(&str, Box<dyn Fn() -> Game>, bool)> = vec![
        ("no mod, default map", Box::new(|| darts(vec![])), true),
        ("ricochet (Wasm, field get/set per dart)", Box::new(|| darts(vec![wasm("ricochet", "ricochet", "ricochet:ricochet")])), true),
        ("no mod, Infernal co-op", Box::new(|| infernal(vec![])), false),
        ("versus-lanes (Wasm, commands every step)", Box::new(|| infernal(vec![wasm("versus-lanes", "versus_lanes", "versus-lanes:lanes")])), false),
        ("versus-lanes (Rhai, commands every step)", Box::new(|| infernal(vec![rhai("tools/mod_examples/versus-lanes/lanes.rhai", "versus-lanes:lanes")])), false),
        ("trap-bloons (Wasm, every bloon spawn and gone)", Box::new(|| darts(vec![wasm("trap-bloons", "trap_bloons", "trap-bloons:traps")])), true),
    ];
    // (Tests build Rhai's JSON for every event, for `check_event`; off here, as in the game.)
    crate::mod_runtime::ALWAYS_JSON.with(|c| c.set(false));
    for (name, make, rounds) in &cases {
        let (ns, end) = time(make.as_ref(), *rounds);
        eprintln!("BENCH {name}: {:.1} us/step | {end}", ns / 1000.0);
    }
    // The JSON's cost: the Wasm-only case with every event's JSON built anyway (as before).
    crate::mod_runtime::ALWAYS_JSON.with(|c| c.set(true));
    let (ns, end) = time(&|| darts(vec![wasm("trap-bloons", "trap_bloons", "trap-bloons:traps")]), true);
    eprintln!("BENCH trap-bloons, JSON built for every event: {:.1} us/step | {end}", ns / 1000.0);
}

#[test]
#[ignore = "probe"]
fn mod_bench_probe() {
    let mut g = infernal(vec![wasm("versus-lanes", "versus_lanes", "versus-lanes:lanes")]);
    for s in 0..400 {
        g.step();
        if [0, 1, 60, 399].contains(&s) {
            eprintln!("PROBE step {s}: widgets {:?} cash {:.0} active {} bloons {}", g.mod_runtime.widgets.iter().map(|w| (w.widget.id.clone(), w.widget.player)).collect::<Vec<_>>(), g.cash, g.mod_runtime.active(), g.bloons.len());
        }
    }
}

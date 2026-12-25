//! The Rhai example mods under `tools/mod_examples` (and the docs' Rhai twins kept there), loaded
//! and run with no game data: each example's sim script in a small game for its hooks and many
//! steps, its presentation module (if any) every frame beside it. Every one must still be running at
//! the end, and a presentation module must not change the game. The game-data runs, which also
//! check each example's effect in a real game, are in `game/mod_example_tests.rs`.
use super::*;
use crate::mod_present::{Input, Layer};

const EX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples");

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{EX}/{path}")).unwrap_or_else(|e| panic!("{path}: {e}"))
}
/// An example's Rhai sim script, with its Rhai presentation module if it has one (as `mod.script`).
fn def(id: &str, sim: &str, present: Option<&str>, tick_interval: u32) -> Definition {
    let present = present.map_or_else(Present::default, |p| Present {
        module: format!("assets/scripts/{id}.present.rhai"), digest: String::new(), bytes: std::sync::Arc::new(read(p).into_bytes()),
    });
    Definition { present, api: 2, id: id.into(), source: read(sim), tick_interval, module: String::new(), digest: String::new(), bytes: Default::default() }
}
/// A small game with no game data: a straight track, no towers or bloons of its own.
fn game(defs: Vec<Definition>) -> Game {
    let d: crate::data::GameData = serde_json::from_value(json!({"bloon_mutator_data":{},"bloons":{},
        "map":{"areas":[],"path":[[0.0,0.0],[400.0,0.0]]},"rounds":[],"start":{"cash":650,"lives":100},"towers":{}})).unwrap();
    let mut g = Game::new(d);
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(defs);
    g
}
fn input(frame: u32) -> Input {
    let dt = 1.0 / 60.0;
    Input { slot: 0, dt, now: 1.0 + frame as f64 * dt, look: None, keys: 0, sps: 60.0, screen: [800.0, 600.0] }
}
/// Runs `def` for `steps` steps after `on_new_game` (`each` before every step), with its
/// presentation layer if `present`. Returns the game and the co-op digests along the way.
fn run(def: &Definition, present: bool, steps: u32, each: &dyn Fn(&mut Game, u32)) -> (Game, Vec<[u8; 32]>) {
    let mut g = game(vec![def.clone()]);
    let mut layer = Layer::default();
    layer.sync(&g.mod_runtime);
    g.mod_event("on_new_game", None);
    let mut digests = Vec::new();
    for s in 0..steps {
        each(&mut g, s);
        g.step();
        if s % 30 == 0 { digests.push(g.coop_digest()); }
        if present {
            layer.pull(&mut g.mod_runtime);
            layer.frame(&g, &input(s));
        }
    }
    let id = &def.id;
    assert!(g.mod_runtime.scripts.iter().all(|s| !s.disabled), "{id}: the sim script was stopped (see the log above)");
    if present && !def.present.module.is_empty() { assert!(layer.active(), "{id}: the presentation module was stopped (see the log above)"); }
    (g, digests)
}
/// Runs `def` with and without its presentation module: both keep running, and the game is the same.
fn runs(def: Definition, steps: u32, each: &dyn Fn(&mut Game, u32)) -> Game {
    let (g, with) = run(&def, true, steps, each);
    let (_, without) = run(&def, false, steps, each);
    assert_eq!(with, without, "{}: the presentation module changed the game", def.id);
    g
}
fn none(_: &mut Game, _: u32) {}
/// Player 0 presses `key`, as its input batch delivers it.
fn key(g: &mut Game, key: &str) {
    let code = crate::mod_input::key_code(key).unwrap();
    g.mod_input(0, &[rrbtd6_coop::InputEvent::Key { code, action: crate::mod_input::DOWN, mods: 0 }], 0, None, &[]);
}

/// Publishing to a presentation module, cash commands, `on_leak`: Leak Insurance (Rhai twin).
#[test] fn leak_insurance_rhai_runs() {
    runs(def("leak-insurance-rhai:insurance", "leak-insurance-rhai/sim.rhai", Some("leak-insurance-rhai/present.rhai"), 1), 600, &none);
}
/// Messages from a presentation module to the sim script: Predict Walk (Rhai twin).
#[test] fn predict_walk_rhai_runs() {
    runs(def("predict-walk-rhai:walk", "predict-walk-rhai/sim.rhai", Some("predict-walk-rhai/present.rhai"), 1), 600, &none);
}
/// Statuses and a shader's data from a presentation module: Status Glow (Rhai twin).
#[test] fn status_glow_rhai_runs() {
    runs(def("status-glow-rhai:glow", "status-glow-rhai/sim.rhai", Some("status-glow-rhai/present.rhai"), 60), 600, &none);
}
/// The mod camera and the pointer lock, per player, from keys: Orbit Camera's Rhai twin. Each press
/// of C moves player 0 on: orbit, mouse look, the stock camera.
#[test] fn orbit_camera_rhai_runs() {
    let d = def("orbit-camera:orbit", "orbit-camera/orbit.rhai", None, 1);
    let at = |presses: u32| {
        let (g, _) = run(&d, false, 120, &|g: &mut Game, s: u32| if s < presses { key(g, "C") });
        g.mod_runtime.camera.cameras[0].is_some()
    };
    assert!(!at(0), "no camera until C is pressed");
    assert!(at(1), "orbit");
    assert!(at(2), "mouse look");
    assert!(!at(3), "back to the stock camera");
}
/// Keys and the mouse, claimed: Spike Drop's Rhai twin. Spikes need its projectile template, which
/// only the built mod declares, so here B does nothing visible; the hooks must still run cleanly.
#[test] fn spike_drop_rhai_runs() {
    let d = def("spike-drop:drop", "spike-drop/drop.rhai", None, 60);
    run(&d, false, 120, &|g: &mut Game, s: u32| {
        if s == 0 {
            // As its mod.py: mod.input(claim_keys=["B"], mouse_move=True).
            let decl: crate::mod_input::Decl = serde_json::from_value(json!({"claim_keys": ["B"], "mouse_move": true})).unwrap();
            g.mod_input_claims = crate::mod_input::Claims::new([("spike-drop", &decl)]);
        }
        if s == 10 {
            let spot = rrbtd6_coop::Spot { at: [100.0, 0.0], screen: [400.0, 300.0], over_map: true };
            g.mod_input(0, &[rrbtd6_coop::InputEvent::Move { spot, delta: [0.0; 2] }], 0, None, &[]);
        }
        if s == 20 || s == 30 { key(g, "B"); }
    });
}
/// A versus match's rules (income, per-player panels, the score): Versus Lanes' Rhai twin, from
/// `on_match_start` up to just before its first wave (20 s). The waves spawn real bloons on the
/// map's two lanes, which only game data has: `game/mod_versus_tests.rs` plays whole matches.
#[test] fn versus_lanes_rhai_runs() {
    let d = def("versus-lanes:lanes", "versus-lanes/lanes.rhai", None, 60);
    let (g, _) = run(&d, false, 19 * 60, &|g: &mut Game, s: u32| if s == 0 { g.mod_event("on_match_start", None) });
    assert!(!g.mod_runtime.widgets.is_empty(), "its panels are up");
}
/// Tower Fusion on an empty map: its button, both picks refused, and the picking put away. Whole
/// fusions on made-up towers: `game/fusion_mod_tests.rs`.
#[test] fn fusion_rhai_runs() {
    let d = def("fusion:fusion", "fusion/fusion.rhai", None, 30);
    let (g, _) = run(&d, false, 600, &|g: &mut Game, s: u32| match s {
        60 | 300 | 400 => g.mod_event("fuse", Some("fusion:fusion")),
        120 | 180 => g.mod_map_pick("fusion:fusion", "keep", [s as f32, 0.0]),
        _ => {}
    });
    assert!(g.mod_runtime.widgets.iter().any(|w| w.widget.id == "fuse0"), "its button is up");
    assert_eq!(g.mod_runtime.picks.len(), 1, "opened, put away, opened again");
}
/// The presentation-only Rhai module of First Person (its sim side is a Wasm build): it compiles
/// and has its `on_frame`.
#[test] fn first_person_rhai_presentation_compiles() {
    crate::mod_present::RhaiModule::new(&read("first-person-rhai/present.rhai"), "first-person-rhai").unwrap();
}
/// Every `.rhai` file under tools/mod_examples is run by a test here.
#[test] fn every_rhai_example_is_covered() {
    let this = include_str!("mod_examples_tests.rs");
    let mut missing = Vec::new();
    for dir in std::fs::read_dir(EX).unwrap() {
        let dir = dir.unwrap().path();
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        for f in files {
            let f = f.unwrap().path();
            if f.extension().is_some_and(|e| e == "rhai") {
                let rel = format!("{}/{}", dir.file_name().unwrap().to_string_lossy(), f.file_name().unwrap().to_string_lossy());
                if !this.contains(&format!("\"{rel}\"")) { missing.push(rel); }
            }
        }
    }
    assert!(missing.is_empty(), "add a test for {missing:?}");
}

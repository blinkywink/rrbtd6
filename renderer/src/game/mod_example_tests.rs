//! The examples under `tools/mod_examples`, built with the current SDK and run in a real game: the
//! official mod API v2 example tests. They fail, not skip, when an example is not built:
//! `sh tools/mod_examples/build_all.sh` (see `tools/mod_api_tests.sh`, which runs the whole suite).
use super::tests_support::{game, place_near};
use super::*;
use crate::mod_runtime::{Definition, Present, Runtime};
use std::sync::Arc;

/// A built example's Wasm module (`target/wasm32-unknown-unknown/release/<file>.wasm`).
pub(super) fn built(example: &str, file: &str) -> Vec<u8> {
    let path = format!("{}/../tools/mod_examples/{example}/target/wasm32-unknown-unknown/release/{file}.wasm", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}\nbuild it first: sh tools/mod_examples/build_all.sh {example}"))
}
/// A built example's manifest (`out/mod.json`, from `modsdk.py build`).
pub(super) fn manifest(example: &str) -> crate::modding::Manifest {
    let path = format!("{}/../tools/mod_examples/{example}/out/mod.json", env!("CARGO_MANIFEST_DIR"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}\nbuild it first: sh tools/mod_examples/build_all.sh {example}"));
    crate::modding::Manifest::parse(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"))
}
/// A sim script (and its presentation module) of a built example.
pub(super) fn script(id: &str, sim: Vec<u8>, present: Option<Vec<u8>>, tick_interval: u32) -> Definition {
    let present = present.map_or_else(Present::default, |p| Present { module: format!("assets/scripts/{id}.present.wasm"), digest: String::new(), bytes: Arc::new(p) });
    Definition { present, api: 2, id: id.into(), source: String::new(), tick_interval, module: String::new(), digest: String::new(), bytes: Arc::new(sim) }
}
/// A Rhai sim script with a Rhai presentation module (an example's `sim.rhai` and `present.rhai`).
pub(super) fn rhai_script(id: &str, sim: &str, present: &str, tick_interval: u32) -> Definition {
    let present = Present { module: format!("assets/scripts/{id}.present.rhai"), digest: String::new(), bytes: Arc::new(present.as_bytes().to_vec()) };
    Definition { present, api: 2, id: id.into(), source: sim.into(), tick_interval, module: String::new(), digest: String::new(), bytes: Default::default() }
}
/// A game as the app loads an example: its content, statuses and shaders declared, its scripts running.
pub(super) fn example_game(manifest: &crate::modding::Manifest, scripts: Vec<Definition>) -> Game {
    let original = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/game/game.json")).expect("game.json");
    let json = crate::modding::content::compile(&original, &[manifest]).unwrap();
    let mut d: crate::data::GameData = serde_json::from_str(&json).unwrap();
    d.mode = String::new();
    d.mod_shaders = manifest.shaders.iter().map(|s| crate::mod_shaders::Decl::of(&manifest.id, &manifest.name, s)).collect();
    let mut g = Game::new(d);
    g.cash = 1e9;
    g.freeplay_seed = 1;
    g.mod_runtime = Runtime::new(scripts);
    g
}
fn input(frame: u32) -> crate::mod_present::Input {
    let dt = 1.0 / 60.0;
    crate::mod_present::Input { slot: 0, dt, now: 1.0 + frame as f64 * dt, look: None, keys: 0, sps: 60.0, screen: [800.0, 600.0] }
}

/// `tools/mod_examples/status-glow`: a tower's hit poisons a bloon (the sim module); the
/// presentation module reads it and writes its texel of the `glow` data texture, the uniform and the
/// bloon's look slot, while the co-op checksum stays what a game without the presentation module has.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn status_glow_presentation_lights_poisoned_bloons_and_changes_nothing_else() {
    let (sim, present) = (built("status-glow", "status_glow_sim"), built("status-glow", "status_glow_present"));
    status_glow_lights_poisoned_bloons("status-glow", || script("status-glow:glow", sim.clone(), Some(present.clone()), 60));
}
/// The Rhai twin (`tools/mod_examples/status-glow-rhai`): the same, a Rhai sim script and a Rhai presentation module.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn status_glow_rhai_presentation_lights_poisoned_bloons_and_changes_nothing_else() {
    status_glow_lights_poisoned_bloons("status-glow-rhai", || rhai_script("status-glow-rhai:glow",
        include_str!("../../../tools/mod_examples/status-glow-rhai/sim.rhai"), include_str!("../../../tools/mod_examples/status-glow-rhai/present.rhai"), 60));
}
fn status_glow_lights_poisoned_bloons(example: &str, def: impl Fn() -> Definition) {
    let m = manifest(example);
    let run = |with_layer: bool| {
        let mut g = example_game(&m, vec![def()]);
        assert_eq!(g.mod_runtime.frame_modules.len(), 1);
        let dart = g.tower_defs.iter().position(|(n, _)| n == "DartMonkey").unwrap();
        let len = g.track.length();
        place_near(&mut g, dart, len * 0.3);
        let mut layer = crate::mod_present::Layer::default();
        layer.sync(&g.mod_runtime);
        let (mut lit, mut slots, mut digest) = (0u32, 0usize, blake3::Hasher::new());
        for s in 0..900u32 {
            // (Early rounds' bloons pop at the first hit, so poison would not outlast it: Ceramics do.)
            if s % 100 == 0 { let at = g.mod_track_info(0).unwrap().1 + 40.0; g.spawn(g.by_name["Ceramic"], at); }
            g.step();
            if s % 10 == 0 { digest.update(&g.coop_digest()); }
            if with_layer {
                layer.pull(&mut g.mod_runtime);
                let drawn = layer.frame(&g, &input(s));
                slots += drawn.visuals.iter().filter(|op| matches!(op, crate::mod_visual::Op::Show(_, _, Some((l, _))) if l.slot.is_some())).count();
                g.mod_runtime.visuals.apply(drawn.visuals);
                let staging = g.mod_shader_data.lock().unwrap();
                let data = &staging.mods[example];
                if data.tex[0].bytes.chunks(4).any(|t| t[3] == 255 && t[0] > 0) { lit += 1; }
            }
        }
        let poisoned = g.bloons.iter().any(|b| b.mod_data.as_deref().into_iter().flatten().any(|s| !s.statuses.is_empty()));
        (digest.finalize(), lit, slots, g.popped, poisoned)
    };
    let (with, lit, slots, _, _) = run(true);
    let (without, none, _, _, _) = run(false);
    assert_eq!(with, without, "the presentation module changed the game");
    assert!(lit > 0 && slots > 0, "a poisoned bloon got a glow texel ({lit} frames) and a slot look ({slots})");
    assert_eq!(none, 0);
}

/// `tools/mod_examples/leak-insurance`: the sim module `publish`es the banked points, and the
/// presentation module puts them on screen as text; running it changes no checksum.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn leak_insurance_presentation_shows_the_published_points_and_changes_nothing_else() {
    let (sim, present) = (built("leak-insurance", "leak_insurance"), built("leak-insurance", "leak_insurance_present"));
    leak_insurance_shows_points("leak-insurance", || script("leak-insurance:insurance", sim.clone(), Some(present.clone()), 1));
}
/// The Rhai twin (`tools/mod_examples/leak-insurance-rhai`): the same, a Rhai sim script and a Rhai presentation module.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn leak_insurance_rhai_presentation_shows_the_published_points_and_changes_nothing_else() {
    leak_insurance_shows_points("leak-insurance-rhai", || rhai_script("leak-insurance-rhai:insurance",
        include_str!("../../../tools/mod_examples/leak-insurance-rhai/sim.rhai"), include_str!("../../../tools/mod_examples/leak-insurance-rhai/present.rhai"), 1));
}
fn leak_insurance_shows_points(example: &str, def: impl Fn() -> Definition) {
    let m = manifest(example);
    let run = |with_layer: bool| {
        let mut g = example_game(&m, vec![def()]);
        let len = g.track.length();
        for (name, at) in [("TackShooter", 0.3), ("DartMonkey", 0.2), ("DartMonkey", 0.4)] {
            let d = g.tower_defs.iter().position(|(n, _)| n == name).unwrap();
            place_near(&mut g, d, len * at);
        }
        let mut layer = crate::mod_present::Layer::default();
        layer.sync(&g.mod_runtime);
        let (mut digest, mut lines) = (blake3::Hasher::new(), Vec::<String>::new());
        for s in 0..2500u32 {
            if !g.round_active && !g.game_over && g.round < 8 { g.start_round(); }
            g.step();
            if s % 50 == 0 { digest.update(&g.coop_digest()); }
            if with_layer {
                layer.pull(&mut g.mod_runtime);
                for t in layer.frame(&g, &input(s)).texts { if lines.last() != Some(&t.text) { lines.push(t.text); } }
            }
        }
        (digest.finalize(), lines)
    };
    let (with, lines) = run(true);
    let (without, none) = run(false);
    assert_eq!(with, without, "the presentation module changed the game");
    assert!(none.is_empty());
    assert!(lines.iter().any(|l| l.starts_with("Leak insurance: ") && l.ends_with(" pops to the next)")), "{lines:?}");
    assert!(lines.iter().any(|l| !l.starts_with("Leak insurance: 0 points")), "points were banked and shown: {lines:?}");
}

/// A Rhai sim script with a Rhai presentation module: the sim `publish`es and `to_present`s, the
/// presentation module shows both, and the co-op checksum is what a game without the module has.
#[test]
#[cfg_attr(not(rrbtd6_game_data), ignore = "requires locally extracted game data")]
fn a_rhai_sim_script_feeds_a_rhai_presentation_module_and_changes_nothing_else() {
    const SIM: &str = r#"
        fn on_tick(ctx) {
            let b = blob();
            b.push(ctx.tick % 200);
            publish(b);
            let m = blob();
            m.push(7);
            to_present(m);
            []
        }
    "#;
    const PRESENT: &str = r#"
        fn on_frame(dt) {
            let p = published();
            if p != () { overlay_text(8.0, 8.0, "published " + p.len(), 0xffffff, 16.0); }
            let m = recv();
            if m != () {
                if this.got == () { this.got = 0; }
                this.got += m[0];
                overlay_text(8.0, 40.0, "got " + this.got, 0xffffff, 16.0);
            }
        }
    "#;
    let run = |with_present: bool| {
        let mut g = game();
        g.freeplay_seed = 1;
        let present = Present { module: "assets/scripts/rhai.present.rhai".into(), digest: String::new(), bytes: Arc::new(PRESENT.as_bytes().to_vec()) };
        g.mod_runtime = Runtime::new(vec![Definition { present, api: 2, id: "rhai-sim:s".into(), source: SIM.into(), tick_interval: 1, module: String::new(), digest: String::new(), bytes: Default::default() }]);
        assert_eq!(g.mod_runtime.frame_modules.len(), 1);
        let mut layer = crate::mod_present::Layer::default();
        layer.sync(&g.mod_runtime);
        let (mut digest, mut lines) = (blake3::Hasher::new(), Vec::<String>::new());
        for s in 0..120u32 {
            g.step();
            if s % 10 == 0 { digest.update(&g.coop_digest()); }
            if with_present {
                layer.pull(&mut g.mod_runtime);
                for t in layer.frame(&g, &input(s)).texts { if lines.last() != Some(&t.text) { lines.push(t.text); } }
            }
        }
        (digest.finalize(), lines)
    };
    let (with, lines) = run(true);
    let (without, none) = run(false);
    assert_eq!(with, without, "the presentation module changed the game");
    assert!(none.is_empty());
    assert!(lines.iter().any(|l| l == "published 1"), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("got ") && l != "got 0"), "{lines:?}");
}

/// A Rhai sim script may have a presentation module (it used to need a Wasm sim module).
#[test]
fn a_rhai_sim_script_may_have_a_presentation_module() {
    let def = |present: &str| Definition { present: Present { module: present.into(), digest: "0".repeat(64), bytes: Default::default() }, api: 2, id: "m:x".into(), source: "fn on_tick(ctx) { [] }".into(), tick_interval: 1, module: String::new(), digest: String::new(), bytes: Default::default() };
    assert!(def("assets/scripts/x.present.rhai").validate().is_ok());
    assert!(def("assets/scripts/x.present.wasm").validate().is_ok());
    assert!(def("x.txt").validate().is_err());
}

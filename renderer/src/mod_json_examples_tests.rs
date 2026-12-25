//! The example mods in `mods/examples/` (a tower variant, a custom round set, a look-and-feel mod)
//! load as the game loads a mod from the Mods folder: the manifest read and checked, its files
//! checked, its content compiled onto game data that the game then reads. The game data is a small
//! stand-in with the names the examples use (DartMonkey, Medium, the standard rounds); nothing from
//! BTD6.
use crate::modding::{Manifest, content};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn folder(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/examples").join(id)
}

fn stand_in() -> Value {
    let p = json!({"pierce":1,"radius":3,"damage":1,"immune":0,"speed":400,"lifespan":1.0});
    let tier = json!({"range":32,"attacks":[{"range":32,"camo":false,"weapons":[{"rate":0.95,"emission":{"kind":"Single"},"projectile":p,"crit":null}]}]});
    // (As build_game_data.py writes a mode: `round_set` is always there, null for the standard rounds.)
    let mode = json!({"round_set":null,"cash":650,"lives":150,"sell":0.7,"cost_mult":1.0,"speed_mult":1.0,"speed_add":0.0,"start_round":1,"end_round":40,"bonus":null});
    json!({"start":{"cash":650,"lives":150},"bloon_mutator_data":{},
        "bloons":{"Red":{"speed":25,"maxHealth":1,"radius":6,"leakDamage":1,"children":[],"sprite":null},
                  "Blue":{"speed":35,"maxHealth":1,"radius":6,"leakDamage":2,"children":["Red"],"sprite":null}},
        "towers":{"DartMonkey":{"cost":200,"range":32,"radius":6,"icon":"DartMonkeyIcon"},"TackShooter":{"cost":280,"range":23,"radius":6,"icon":"TackIcon"}},
        "tower_tiers":{"DartMonkey":{"tiers":{"000":tier,"100":tier},"upgrades":[{"name":"Sharp Shots","cost":140,"path":0,"tier":0}]}},
        "shop":[{"id":"DartMonkey","cost":200,"set":1,"hero":false,"icon":"DartMonkeyIcon"},{"id":"TackShooter","cost":280,"set":1,"hero":false,"icon":"TackIcon"}],
        "heroes":[],
        "rounds":[[{"bloon":"Red","count":20,"start":0,"duration":17}],[{"bloon":"Red","count":35,"start":0,"duration":20}]],
        "modes":{"Medium":mode},"mode":"",
        "map":{"areas":[],"path":[[-158,0],[158,0]]}})
}

/// The example loaded as the game loads it: (manifest, compiled game data).
fn load(id: &str) -> (Manifest, Value) {
    let dir = folder(id);
    let bytes = std::fs::read(dir.join("mod.json")).unwrap();
    let m = Manifest::parse(&bytes).unwrap_or_else(|e| panic!("{id}: {e}"));
    assert_eq!(m.id, id, "the folder is named after the mod's id");
    crate::mod_visual::check_files(&dir, &m.id, &m.icons).unwrap_or_else(|e| panic!("{id}: {e}"));
    crate::mod_shaders::check_files(&dir, &m.id, m.shaders.as_ref()).unwrap_or_else(|e| panic!("{id}: {e}"));
    let out = content::compile(&stand_in().to_string(), &[&m]).unwrap_or_else(|e| panic!("{id}: {e}"));
    let game: Value = serde_json::from_str(&out).unwrap();
    // The game reads the result and starts a match on it.
    let data: crate::data::GameData = serde_json::from_value(game.clone()).unwrap();
    let mut g = crate::game::Game::new(data);
    g.step();
    (m, game)
}

#[test]
fn every_example_mod_has_a_test_here() {
    let mut ids: Vec<String> = std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../mods/examples")).unwrap()
        .filter_map(|e| e.ok()).filter(|e| e.path().join("mod.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    ids.sort();
    assert_eq!(ids, ["limits-off", "night-theme", "sharp-darts", "short-rounds"], "a new example gets a test in mod_json_examples_tests.rs");
}

/// A tower variant: a copy of the Dart Monkey with its own cost and pierce, in the shop after it.
#[test]
fn sharp_darts_adds_a_dart_monkey_variant_after_the_dart_monkey() {
    let (_, game) = load("sharp-darts");
    assert_eq!(game["towers"]["SharpDartMonkey"]["cost"], json!(260));
    let shop: Vec<&str> = game["shop"].as_array().unwrap().iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(shop, ["DartMonkey", "SharpDartMonkey", "TackShooter"]);
    assert_eq!(game["tower_tiers"]["SharpDartMonkey"]["tiers"]["000"]["attacks"][0]["weapons"][0]["projectile"]["pierce"], json!(3));
    assert_eq!(game["tower_tiers"]["DartMonkey"]["tiers"]["000"]["attacks"][0]["weapons"][0]["projectile"]["pierce"], json!(1), "the original keeps its own");
    assert_eq!(game["tower_tiers"]["SharpDartMonkey"]["upgrades"], game["tower_tiers"]["DartMonkey"]["upgrades"], "its upgrades come with it");
    assert_eq!(game["mod_text"]["SharpDartMonkey"], json!("Sharp Dart Monkey"));
}

/// A custom round set: the standard rounds copied, the first replaced, played by a new mode.
#[test]
fn short_rounds_adds_a_round_set_and_a_mode_that_plays_it() {
    let (_, game) = load("short-rounds");
    let set = &game["round_sets"]["ShortRounds"];
    assert_eq!(set[0], json!([{"bloon":"Blue","count":25,"start":0,"duration":5}]));
    assert_eq!(set[1], game["rounds"][1], "the other rounds are the standard ones");
    assert_eq!(game["rounds"][0][0]["bloon"], json!("Red"), "the standard rounds are unchanged");
    assert_eq!(game["modes"]["Short"]["round_set"], json!("ShortRounds"));
    assert_eq!(game["modes"]["Short"]["end_round"], json!(20));
    assert_eq!(game["modes"]["Short"]["cash"], game["modes"]["Medium"]["cash"], "the rest of Medium");
    // A match on the new mode plays the new first round.
    let mut d: crate::data::GameData = serde_json::from_value(game).unwrap();
    d.mode = "Short".into();
    let mut g = crate::game::Game::new(d);
    g.start_round();
    for _ in 0..120 {
        g.step();
    }
    assert!(g.bloons.iter().any(|b| g.bloon_name(b.kind) == Some("Blue")), "Blues from the short set's first round");
}

/// Caps lifted in every state of five towers, however deep; a switch at 0 leaves its own alone.
#[test]
fn limits_off_raises_what_is_switched_on() {
    let m = Manifest::parse(&std::fs::read(folder("limits-off").join("mod.json")).unwrap()).unwrap();
    let mut d = stand_in();
    // (Beside a plain tower's own fields, under names the game doesn't read.)
    let plain = d["tower_tiers"]["DartMonkey"]["tiers"]["000"].clone();
    let state = |inner: Value| {
        let mut tiers = json!({"000":plain.clone(),"500":plain.clone()});
        tiers["000"]["test"] = inner.clone();
        tiers["500"]["test"] = json!([{"deep":inner}]);
        json!({"tiers":tiers,"upgrades":[]})
    };
    d["tower_tiers"]["EngineerMonkey"] = state(json!({"permanent":{"rate":0.9,"village_range":1.0,"max_stacks":10,"buff_max":10}}));
    d["tower_tiers"]["Alchemist"] = state(json!({"brew":{"id":"B","replaces":[],"shots":25}}));
    d["tower_tiers"]["BeastHandler"] = state(json!({"leash_power":{"Piranha":{"max":12,"stun_div":0.0}}}));
    d["tower_tiers"]["WizardMonkey"] = state(json!({"necro":{"roundsBeforeDecay":2,"maxRbeStored":500.0,"maxRbeSpawnedPerSecond":200,"maxPiercePerBloon":10,"damageStackMax":3,"rateStackMax":5}}));
    d["tower_tiers"]["MonkeyVillage"] = state(json!({"supports":[{"id":"Drums","stacks":1},{"id":"Many","stacks":200}]}));
    let mut values = m.default_values();
    assert_eq!(values.len(), 5);
    values.insert("villages".into(), 0.0);
    let m = m.with_settings(&values).unwrap();
    let out: Value = serde_json::from_str(&content::compile(&d.to_string(), &[&m]).unwrap()).unwrap();
    let at = |t: &str, p: &str| [out["tower_tiers"][t]["tiers"]["000"]["test"].pointer(p).cloned(), out["tower_tiers"][t]["tiers"]["500"]["test"][0]["deep"].pointer(p).cloned()];
    let both = |v: Value| [Some(v.clone()), Some(v)];
    assert_eq!(at("EngineerMonkey", "/permanent/max_stacks"), both(json!(100)));
    assert_eq!(at("EngineerMonkey", "/permanent/buff_max"), both(json!(100)));
    assert_eq!(at("Alchemist", "/brew/stack"), both(json!(100)));
    assert_eq!(at("BeastHandler", "/leash_power/Piranha/limit"), both(json!(100_000)));
    assert_eq!(at("WizardMonkey", "/necro/maxRbeStored"), both(json!(1_000_000.0)), "a float stays one");
    assert_eq!(at("WizardMonkey", "/necro/damageStackMax"), both(json!(1000)));
    assert_eq!(at("WizardMonkey", "/necro/rateStackMax"), both(json!(5)), "not lifted: ten stacks would leave no wait at all");
    assert_eq!(at("MonkeyVillage", "/supports"), both(json!([{"id":"Drums","stacks":1},{"id":"Many","stacks":200}])), "switched off");
    let m = Manifest::parse(&std::fs::read(folder("limits-off").join("mod.json")).unwrap()).unwrap();
    let on = m.with_settings(&m.default_values()).unwrap();
    let out: Value = serde_json::from_str(&content::compile(&d.to_string(), &[&on]).unwrap()).unwrap();
    assert_eq!(out["tower_tiers"]["MonkeyVillage"]["tiers"]["000"]["test"]["supports"], json!([{"id":"Drums","stacks":100},{"id":"Many","stacks":200}]), "lifted, never lowered");
}

/// A look-and-feel mod: its page's accent and shader hooks on the map and sprites.
#[test]
fn night_theme_declares_its_accent_and_shaders() {
    let (m, game) = load("night-theme");
    assert_eq!(m.accent.as_deref(), Some("purple"));
    let shaders = game["mod_shaders"].as_array().expect("its shader hooks reach the game");
    assert_eq!(shaders.len(), 1);
    let targets = shaders[0]["targets"].as_object().unwrap();
    assert_eq!(targets.keys().collect::<Vec<_>>(), ["map", "sprites"]);
    let glsl = crate::mod_shaders::read_hook(&folder("night-theme"), "shaders/night.glsl").unwrap();
    assert!(glsl.contains("vec4 rtd6_fragment(vec4 stock)"));
}

/// A manifest mistake names where it is: the JSON path, then serde's line and column.
#[test]
fn a_manifest_mistake_names_its_json_path() {
    let bad = br#"{"api_version":1,"id":"x","name":"X","version":"1",
        "content":[{"op":"text","entries":{}},{"op":"tower","id":"A","base":"DartMonkey","pach":{}}]}"#;
    let e = Manifest::parse(bad).unwrap_err();
    assert!(e.starts_with("Invalid manifest: content[1]"), "{e}");
    assert!(e.contains("pach") && e.contains("line 2"), "{e}");
    let e = Manifest::parse(br#"{"api_version":1,"id":"x","name":"X","version":1}"#).unwrap_err();
    assert!(e.starts_with("Invalid manifest: version: invalid type"), "{e}");
    // A mistake with no path (the whole file) reads as before.
    let e = Manifest::parse(b"[").unwrap_err();
    assert!(e.starts_with("Invalid manifest: ") && e.contains("line 1"), "{e}");
}

/// A content edit that fails names its place in the list and its op.
#[test]
fn a_failing_content_edit_names_its_place_and_op() {
    let m = Manifest::parse(br#"{"api_version":1,"id":"x","name":"X","version":"1","content":[
        {"op":"text","entries":{"K":"V"}},{"op":"set","path":"/towers/Nope/cost","value":1}]}"#).unwrap();
    let e = content::compile(&stand_in().to_string(), &[&m]).unwrap_err();
    assert!(e.contains("content[1] (set): Content path does not exist: /towers/Nope/cost"), "{e}");
    let m = Manifest::parse(br#"{"api_version":1,"id":"x","name":"X","version":"1","content":[
        {"op":"set","path":"/start/cash","value":1},{"op":"set","path":"/start/cash","value":2}]}"#).unwrap();
    let e = content::compile(&stand_in().to_string(), &[&m]).unwrap_err();
    assert!(e.contains("content[1] (set): conflicting content edits at /start/cash"), "{e}");
}

/// The repo's `mods/examples` is the Mods folder's neighbour in a checkout: it is not a broken mod
/// in the Mods screen, and a mod that happens to be named `examples` still loads.
#[test]
fn the_examples_folder_is_not_listed_as_a_mod() {
    let dir = std::env::temp_dir().join(format!("rrbtd6-examples-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("examples/sharp-darts")).unwrap();
    std::fs::copy(folder("sharp-darts").join("mod.json"), dir.join("examples/sharp-darts/mod.json")).unwrap();
    assert!(crate::modding::Catalog::scan(&dir).entries.is_empty());
    std::fs::write(dir.join("examples/mod.json"), br#"{"api_version":1,"id":"examples","name":"E","version":"1"}"#).unwrap();
    let found = crate::modding::Catalog::scan(&dir);
    assert_eq!(found.entries.len(), 1);
    assert_eq!(found.entries[0].manifest.as_ref().unwrap().id, "examples");
    std::fs::remove_dir_all(&dir).unwrap();
}

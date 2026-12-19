//! Every file format RustTD6 still reads, one fixture per version (renderer/fixtures/saves,
//! hand-written; docs/dev/SAVE_FORMATS.md lists them): each older version loads as this version,
//! and what this version writes loads back the same. A new format version adds its fixture here.
//!
//! When the game save format moves on, `cargo test -p btd6-game -- --ignored write_the_current_game_save_fixture`
//! writes game-format-<FORMAT>.json from the format 1 fixture; the older files are never rewritten.
use crate::local_profile::{Profile, Ranks, migrate};
use crate::presets::Presets;
use crate::saved_games;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/saves").join(name)
}
fn read(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rrbtd6-save-compat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// --- In-game saves (saved_games.rs, `format`) ---

const GAME_SAVES: &[&str] = &["game-format-1-early.json", "game-format-1.json", "game-format-2.json"];

#[test]
fn there_is_a_game_save_fixture_for_every_format() {
    for format in 1..=saved_games::FORMAT {
        assert!(GAME_SAVES.contains(&format!("game-format-{format}.json").as_str()), "a fixture for format {format}");
        assert!(fixture(&format!("game-format-{format}.json")).is_file(), "game-format-{format}.json");
    }
}

#[test]
#[ignore = "writes a fixture; run by hand when saved_games::FORMAT changes"]
fn write_the_current_game_save_fixture() {
    let mut s = saved_games::parse(&read("game-format-1.json")).unwrap();
    s.version = env!("RRBTD6_VERSION").to_owned();
    std::fs::write(fixture(&format!("game-format-{}.json", saved_games::FORMAT)), serde_json::to_string_pretty(&s).unwrap() + "\n").unwrap();
}

#[test]
fn every_game_save_format_loads_as_the_current_one_and_round_trips() {
    for name in GAME_SAVES {
        let s = saved_games::parse(&read(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(s.format, saved_games::FORMAT, "{name}");
        // As written to disk (saved_games::write) and read back: the same save, and the same bytes again.
        let text = serde_json::to_string(&s).unwrap();
        let again = saved_games::parse(text.as_bytes()).unwrap_or_else(|e| panic!("{name} written back: {e}"));
        assert_eq!(again, s, "{name}");
        assert_eq!(serde_json::to_string(&again).unwrap(), text, "{name}");
    }
    // What an older save held is kept through the upgrade.
    let old: Value = serde_json::from_slice(&read("game-format-1.json")).unwrap();
    let s = saved_games::parse(&read("game-format-1.json")).unwrap();
    assert_eq!((s.round, s.cash, s.towers.len(), s.bloons.len()), (12, 845.5, 1, 1));
    assert_eq!(s.towers[0].kind, old["towers"][0]["kind"].as_str().unwrap());
    assert_eq!(s.mods.mods, ["mod-a"]);
}

#[test]
fn a_game_save_from_a_newer_format_is_refused_not_misread() {
    let mut v: Value = serde_json::from_slice(&read("game-format-2.json")).unwrap();
    v["format"] = json!(saved_games::FORMAT + 1);
    assert!(saved_games::parse(v.to_string().as_bytes()).is_err());
}

// --- The profile (local-profile.json; flags mark each migration done) ---

fn ranks() -> Ranks {
    let v: Value = serde_json::from_slice(&read("profile-ranks.json")).unwrap();
    Ranks {
        thresholds: v["thresholds"].as_array().unwrap().iter().filter_map(Value::as_f64).collect(),
        veteran: v["veteranInterval"].as_f64().unwrap(),
        unlocks: v["unlockStrings"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_owned()).collect(),
    }
}
/// A profile file as the game loads it (local_profile::load), then saves it.
fn load_profile(name: &str) -> (Profile, Value) {
    let mut p: Profile = serde_json::from_slice(&read(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    migrate(&mut p, &ranks());
    let saved = serde_json::to_value(&p).unwrap();
    (p, saved)
}

#[test]
fn a_profile_from_the_trophy_era_gets_monkey_money_once() {
    let (p, saved) = load_profile("profile-trophies.json");
    assert_eq!((p.trophies, p.monkey_money, p.money_earned), (0, 75 + crate::local_profile::STARTER_MONEY, 75));
    assert!(p.money_migrated && p.starter_money && p.ranks_migrated);
    assert_eq!((p.name.as_str(), p.wins, p.highest_round), ("Tester", 12, 63));
    // Loaded again: nothing is given twice.
    let mut again: Profile = serde_json::from_value(saved.clone()).unwrap();
    migrate(&mut again, &ranks());
    assert_eq!(serde_json::to_value(&again).unwrap(), saved);
}

#[test]
fn a_profile_from_before_ranks_gets_its_rank_from_its_xp_once() {
    let (p, saved) = load_profile("profile-before-ranks.json");
    assert!(p.ranks_migrated);
    assert_eq!(p.rank, 3, "1500 XP is past the 500 threshold, short of 2000");
    // Rank 3 unlocked one Knowledge point; one is learned already.
    assert_eq!(p.knowledge_points, 0);
    assert_eq!((p.monkey_money, p.money_earned), (900, 900), "already migrated money is left alone");
    let mut again: Profile = serde_json::from_value(saved.clone()).unwrap();
    migrate(&mut again, &ranks());
    assert_eq!(serde_json::to_value(&again).unwrap(), saved);
}

#[test]
fn a_current_profile_round_trips_unchanged() {
    let (_, saved) = load_profile("profile-trophies.json");
    let text = serde_json::to_string_pretty(&saved).unwrap();
    let mut back: Profile = serde_json::from_str(&text).unwrap();
    migrate(&mut back, &ranks());
    assert_eq!(serde_json::to_value(&back).unwrap(), saved);
}

// --- Custom match presets (custom_presets.json) ---

#[test]
fn every_presets_version_loads_and_round_trips() {
    for (name, kept, mods, map) in [("presets-0.json", "Old", 0, ""), ("presets-1.json", "Hard rules", 0, ""),
        ("presets-2.json", "Hard rules", 1, ""), ("presets-3.json", "Hard rules", 1, "custommap:ABCDEF")] {
        let root = temp(name.trim_end_matches(".json"));
        std::fs::copy(fixture(name), crate::presets::path(&root)).unwrap();
        let p = Presets::load(&root);
        assert_eq!(p.list.len(), 1, "{name}");
        assert_eq!((p.list[0].name.as_str(), p.list[0].mods.len(), p.list[0].map.as_str()), (kept, mods, map), "{name}");
        p.save(&root).unwrap();
        assert_eq!(Presets::load(&root), p, "{name} saved and read back");
        std::fs::remove_dir_all(&root).unwrap();
    }
    // A preset that doesn't read is dropped and the file kept aside; the others stay.
    let (p, dropped) = Presets::from_value(serde_json::from_slice(&read("presets-3.json")).unwrap());
    assert_eq!((p.list.len(), dropped, p.selected), (1, 1, None));
}

// --- Co-op rejoin ticket (coop-rejoin.json) ---

#[test]
fn every_coop_rejoin_ticket_version_loads_and_round_trips() {
    for (name, secret, hosts) in [("coop-rejoin-1.json", 0, 0), ("coop-rejoin-2.json", 64, 0), ("coop-rejoin-3.json", 64, 2)] {
        let t: rrbtd6_coop::Ticket = serde_json::from_slice(&read(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((t.slot, t.secret.len(), t.hosts.len()), (1, secret, hosts), "{name}");
        let back: rrbtd6_coop::Ticket = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back, t, "{name}");
    }
}

// --- Mod settings in settings.json, and the bundled RustTD6 Utility mod ---

/// An install's root (local_extracted) with its settings, and the mods folder beside it.
fn install(name: &str) -> (PathBuf, PathBuf) {
    let base = temp(name);
    let root = base.join("local_extracted");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::copy(fixture("settings-mods.json"), root.join("settings.json")).unwrap();
    (root, crate::modding::directory(&base.join("local_extracted")))
}

#[test]
fn saved_mod_switches_and_settings_load_and_survive_a_settings_save() {
    let (root, _) = install("mod-settings");
    let switches = crate::modding::switch_overrides(&root);
    assert_eq!(switches["rusttd6-utility"]["infinite_cash"], true);
    assert_eq!(crate::modding::overrides(&root)["ultimate-crosspathing"]["max_tiers"], json!(12));
    // Another setting saved (as main.rs save_setting does): the mods' keys stay as they were.
    let mut settings: Value = serde_json::from_slice(&std::fs::read(root.join("settings.json")).unwrap()).unwrap();
    let before = settings.clone();
    crate::settings_migrations::set(&mut settings, "volumes", json!([1.0, 1.0, 1.0]));
    for key in ["mods", "mod_switches", "mod_settings"] {
        assert_eq!(settings[key], before[key], "{key}");
    }
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

#[test]
fn an_older_utility_mod_is_replaced_and_its_saved_switches_still_apply() {
    let (root, mods) = install("utility");
    let dir = mods.join("rusttd6-utility");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(fixture("utility-1.0.0.json"), dir.join("mod.json")).unwrap();
    crate::modding::install_bundled(&root);
    let installed = crate::modding::Manifest::parse(&std::fs::read(dir.join("mod.json")).unwrap()).unwrap();
    let bundled = crate::modding::Manifest::parse(crate::modding::BUNDLED_UTILITY).unwrap();
    assert_eq!(installed.version, bundled.version, "the 1.0.0 copy is replaced by this client's");
    assert!(dir.join("icon.png").is_file());
    // The player's choices from settings.json: kept for switches the mod still has, a removed
    // switch ignored, new ones at their defaults.
    let on = installed.switches(&crate::modding::switch_overrides(&root));
    assert_eq!(on["infinite_cash"], true);
    assert_eq!(on["all_knowledge"], false);
    assert!(!on.contains_key("removed_switch"));
    assert_eq!(on.len(), bundled.utility.len());
    // A copy at this client's version, edited by hand, is left as it is.
    let mut edited: Value = serde_json::from_slice(crate::modding::BUNDLED_UTILITY).unwrap();
    edited["description"] = json!("Edited by hand.");
    std::fs::write(dir.join("mod.json"), edited.to_string()).unwrap();
    crate::modding::install_bundled(&root);
    let kept: Value = serde_json::from_slice(&std::fs::read(dir.join("mod.json")).unwrap()).unwrap();
    assert_eq!(kept["description"], json!("Edited by hand."));
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

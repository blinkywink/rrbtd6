//! Custom match presets: named setups (rules, sliders, map or custom map, mods) of the Custom
//! rules editor, shared by the single-player Custom Match and the co-op Custom rules. Local only:
//! one JSON file in the profile folder, written atomically (save_file.rs). Ours (DEVIATIONS.md).
//!
//! This is the store and its rules (apply / update / rename / delete, which of a preset's mods are
//! missing); challenge_editor.rs has the Presets button, list and popups over it.

use rrbtd6_coop::Challenge;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A saved Custom match setup.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    pub rules: Challenge,
    /// The map's directory key (a custom map's `custommap:<code>` key); empty: leave the map.
    #[serde(default)]
    pub map: String,
    /// (Default: a preset written by hand or before mods were saved with it.)
    #[serde(default)]
    pub mods: Vec<String>,
}

/// The presets file's content: the list, and the preset last applied (the one Save updates).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Presets {
    pub list: Vec<Preset>,
    pub selected: Option<String>,
}

/// Why a change was refused.
#[derive(Debug, PartialEq)]
pub enum Refused {
    /// The name is taken: saving over it asks to overwrite first.
    Exists,
    Empty,
    Unknown,
}

/// A preset's mods that aren't installed: the ones the catalogue has (offered for download) and
/// the ones it hasn't (greyed out).
#[derive(Debug, Default, PartialEq)]
pub struct Missing {
    pub downloadable: Vec<String>,
    pub unavailable: Vec<String>,
}

pub fn path(root: &Path) -> PathBuf {
    root.join("custom_presets.json")
}

impl Presets {
    pub fn load(root: &Path) -> Self {
        Self::load_from(&path(root))
    }
    /// The presets file at `file`. A file that isn't JSON at all is moved aside (save_file.rs) and
    /// the list starts empty. A readable file keeps every preset that reads; when some don't (a
    /// hand edit, a field of the wrong type), the file is also copied to its `.damaged` name
    /// first, so the next save doesn't lose them for good.
    pub fn load_from(file: &Path) -> Self {
        let Some(value) = crate::save_file::load_json::<serde_json::Value>(file) else { return Self::default() };
        let (presets, dropped) = Self::from_value(value);
        if dropped > 0 {
            let kept = crate::save_file::damaged_copy(file);
            if std::fs::copy(file, &kept).is_ok() {
                eprintln!("{dropped} custom match preset(s) couldn't be read and were left out; the file is kept as {}.",
                    kept.file_name().unwrap_or_default().to_string_lossy());
            }
        }
        presets
    }
    /// The presets in a file's JSON, and how many entries couldn't be read. Takes the current
    /// form (`{"list": [...], "selected": ...}`) and a bare list of presets (an older or
    /// hand-written file). Names are trimmed; an empty or repeated name is left out; a selected
    /// name that isn't in the list is dropped (Save then asks for a name instead of doing nothing).
    pub fn from_value(value: serde_json::Value) -> (Self, usize) {
        let (entries, selected) = match value {
            serde_json::Value::Array(list) => (list, None),
            serde_json::Value::Object(mut map) => {
                let list = match map.remove("list") { Some(serde_json::Value::Array(list)) => list, _ => Vec::new() };
                let selected = map.remove("selected").and_then(|s| s.as_str().map(|s| s.trim().to_owned()));
                (list, selected)
            }
            _ => return (Self::default(), 1),
        };
        let mut out = Self::default();
        let mut dropped = 0;
        for entry in entries {
            match serde_json::from_value::<Preset>(entry) {
                Ok(mut p) => {
                    p.name = p.name.trim().to_owned();
                    if p.name.is_empty() || out.at(&p.name).is_some() { dropped += 1 } else { out.list.push(p) }
                }
                Err(_) => dropped += 1,
            }
        }
        out.selected = selected.filter(|s| out.at(s).is_some());
        (out, dropped)
    }
    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        crate::save_file::write_json(&path(root), self)
    }
    fn at(&self, name: &str) -> Option<usize> {
        self.list.iter().position(|p| p.name == name)
    }
    pub fn get(&self, name: &str) -> Option<&Preset> {
        self.at(name).map(|i| &self.list[i])
    }
    /// Saves `setup` as a new preset (it becomes the selected one); a taken name is `Exists`.
    pub fn save_new(&mut self, setup: Preset) -> Result<(), Refused> {
        let name = setup.name.trim().to_owned();
        if name.is_empty() { return Err(Refused::Empty); }
        if self.at(&name).is_some() { return Err(Refused::Exists); }
        self.selected = Some(name.clone());
        self.list.push(Preset { name, ..setup });
        Ok(())
    }
    /// Writes `setup` over the preset of its name (the overwrite popup's yes, or Save on the
    /// selected preset); it becomes the selected one.
    pub fn overwrite(&mut self, setup: Preset) -> Result<(), Refused> {
        // (Trimmed as save_new trims, so the overwrite after its `Exists` finds the preset.)
        let name = setup.name.trim().to_owned();
        let at = self.at(&name).ok_or(Refused::Unknown)?;
        self.selected = Some(name.clone());
        self.list[at] = Preset { name, ..setup };
        Ok(())
    }
    /// Applies `name`: the preset to load into the editor; it becomes the selected one.
    pub fn apply(&mut self, name: &str) -> Option<Preset> {
        let p = self.get(name)?.clone();
        self.selected = Some(p.name.clone());
        Some(p)
    }
    /// Save on the selected preset: the current setup written into it.
    /// A selected preset that's gone (deleted elsewhere) is unselected and `Unknown`: the caller
    /// asks for a name instead.
    pub fn update_selected(&mut self, rules: Challenge, map: String, mods: Vec<String>) -> Result<(), Refused> {
        let name = self.selected.clone().ok_or(Refused::Unknown)?;
        if self.at(&name).is_none() {
            self.selected = None;
            return Err(Refused::Unknown);
        }
        self.overwrite(Preset { name, rules, map, mods })
    }
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), Refused> {
        let to = to.trim();
        if to.is_empty() { return Err(Refused::Empty); }
        let at = self.at(from).ok_or(Refused::Unknown)?;
        if to != from && self.at(to).is_some() { return Err(Refused::Exists); }
        self.list[at].name = to.to_owned();
        if self.selected.as_deref() == Some(from) { self.selected = Some(to.to_owned()); }
        Ok(())
    }
    pub fn delete(&mut self, name: &str) -> Result<(), Refused> {
        let at = self.at(name).ok_or(Refused::Unknown)?;
        self.list.remove(at);
        if self.selected.as_deref() == Some(name) { self.selected = None; }
        Ok(())
    }
}

/// The mods of `preset` not in `installed`, split by whether the catalogue lists them.
pub fn missing(preset: &Preset, installed: &[String], catalogue: &[String]) -> Missing {
    let mut out = Missing::default();
    for m in preset.mods.iter().filter(|m| !installed.contains(m)) {
        if catalogue.contains(m) { out.downloadable.push(m.clone()) } else { out.unavailable.push(m.clone()) }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(name: &str, cash: i64, mods: &[&str]) -> Preset {
        Preset { name: name.into(), rules: Challenge { cash, ..Default::default() }, map: "MonkeyMeadow".into(), mods: mods.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn a_preset_saves_applies_and_survives_the_file() {
        let root = std::env::temp_dir().join(format!("rrbtd6-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut p = Presets::load(&root);
        assert!(p.list.is_empty());
        p.save_new(setup("Rush", 500, &["a", "b"])).unwrap();
        p.save_new(setup("Slow", 100, &[])).unwrap();
        p.save(&root).unwrap();
        let mut back = Presets::load(&root);
        assert_eq!(back, p);
        // Apply: the whole setup comes back, and the preset is the selected one.
        let applied = back.apply("Rush").unwrap();
        assert_eq!(applied, setup("Rush", 500, &["a", "b"]));
        assert_eq!(back.selected.as_deref(), Some("Rush"));
        assert!(back.apply("Nope").is_none());
        // Save on the selected preset writes the changes into it only.
        back.update_selected(Challenge { cash: 900, ..Default::default() }, "Tinkerton".into(), vec!["c".into()]).unwrap();
        assert_eq!(back.get("Rush").unwrap().rules.cash, 900);
        assert_eq!((back.get("Rush").unwrap().map.as_str(), back.get("Slow").unwrap().rules.cash), ("Tinkerton", 100));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_presets_mod_settings_survive_the_file() {
        // (A Custom match's own mod setting values: Challenge::mod_settings.)
        let root = std::env::temp_dir().join(format!("rrbtd6-presets-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut rules = Challenge::default();
        rules.mod_settings.insert("ultimate-crosspathing".into(), [("max_tiers".to_owned(), 9.0)].into_iter().collect());
        let mut p = Presets::default();
        p.save_new(Preset { name: "Cross".into(), rules: rules.clone(), map: String::new(), mods: vec!["ultimate-crosspathing".into()] }).unwrap();
        p.save(&root).unwrap();
        let mut back = Presets::load(&root);
        assert_eq!(back.apply("Cross").unwrap().rules.mod_settings, rules.mod_settings);
        assert!(rules.valid());
        // (None: the field isn't written, so older files and rooms read the same.)
        assert!(!serde_json::to_string(&Challenge::default()).unwrap().contains("mod_settings"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn names_overwrite_rename_and_delete() {
        let mut p = Presets::default();
        assert_eq!(p.save_new(setup("  ", 1, &[])), Err(Refused::Empty));
        p.save_new(setup("A", 1, &[])).unwrap();
        // A taken name asks to overwrite; the yes writes over it.
        assert_eq!(p.save_new(setup("A", 2, &[])), Err(Refused::Exists));
        p.overwrite(setup("A", 2, &[])).unwrap();
        assert_eq!((p.list.len(), p.get("A").unwrap().rules.cash), (1, 2));
        assert_eq!(p.overwrite(setup("Z", 2, &[])), Err(Refused::Unknown));
        p.save_new(setup("B", 3, &[])).unwrap();
        assert_eq!(p.rename("A", "B"), Err(Refused::Exists));
        p.rename("B", "C").unwrap();
        assert_eq!(p.selected.as_deref(), Some("C"), "the selected preset keeps its mark through a rename");
        p.delete("C").unwrap();
        assert_eq!(p.selected, None);
        assert_eq!(p.delete("C"), Err(Refused::Unknown));
        assert_eq!(p.update_selected(Challenge::default(), String::new(), vec![]), Err(Refused::Unknown));
    }

    fn temp(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rrbtd6-presets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn save_on_the_applied_preset_changes_only_that_one() {
        let mut p = Presets::default();
        p.save_new(setup("A", 1, &["x"])).unwrap();
        p.save_new(setup("B", 2, &[])).unwrap();
        p.save_new(setup("C", 3, &[])).unwrap();
        p.apply("B").unwrap();
        p.update_selected(Challenge { cash: 20, ..Default::default() }, "Logs".into(), vec!["y".into()]).unwrap();
        assert_eq!(p.get("A").unwrap(), &setup("A", 1, &["x"]));
        assert_eq!(p.get("C").unwrap(), &setup("C", 3, &[]));
        let b = p.get("B").unwrap();
        assert_eq!((b.rules.cash, b.map.as_str(), b.mods.as_slice()), (20, "Logs", &["y".to_string()][..]));
        assert_eq!(p.list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["A", "B", "C"], "order kept");
    }

    #[test]
    fn overwrite_after_exists_finds_a_name_with_spaces() {
        let mut p = Presets::default();
        p.save_new(setup(" Rush ", 1, &[])).unwrap();
        assert_eq!(p.save_new(setup("Rush  ", 2, &[])), Err(Refused::Exists));
        p.overwrite(setup("Rush  ", 2, &[])).unwrap();
        assert_eq!((p.list.len(), p.list[0].name.as_str(), p.list[0].rules.cash), (1, "Rush", 2));
    }

    #[test]
    fn save_on_a_selected_preset_that_is_gone_asks_for_a_name() {
        let mut p = Presets::default();
        p.save_new(setup("A", 1, &[])).unwrap();
        p.selected = Some("Gone".into());
        assert_eq!(p.update_selected(Challenge::default(), String::new(), vec![]), Err(Refused::Unknown));
        assert_eq!(p.selected, None);
        assert_eq!(p.get("A").unwrap(), &setup("A", 1, &[]));
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_the_list_starts_empty() {
        let root = temp("garbage");
        std::fs::write(path(&root), b"{\"list\": [{\"name\": \"Rush\", ").unwrap();
        let p = Presets::load(&root);
        assert_eq!(p, Presets::default());
        assert!(root.join("custom_presets.damaged.json").is_file(), "the damaged file is kept");
        assert!(!path(&root).exists());
        // The next save writes a good file and leaves the damaged copy alone.
        let mut p = p;
        p.save_new(setup("New", 1, &[])).unwrap();
        p.save(&root).unwrap();
        assert_eq!(Presets::load(&root).list.len(), 1);
        assert!(root.join("custom_presets.damaged.json").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn one_bad_preset_doesnt_lose_the_others() {
        let root = temp("one-bad");
        let good = serde_json::to_value(setup("Good", 5, &["m"])).unwrap();
        let file = serde_json::json!({"list": [good, {"name": "Bad", "rules": {"cash": "lots"}, "mods": []}, {"name": 7}], "selected": "Bad"});
        std::fs::write(path(&root), file.to_string()).unwrap();
        let p = Presets::load(&root);
        assert_eq!(p.list, vec![setup("Good", 5, &["m"])]);
        assert_eq!(p.selected, None, "the selected preset didn't read");
        // The original file is copied aside before a save can overwrite the unread presets.
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("custom_presets.damaged.json")).unwrap()).unwrap();
        assert_eq!(kept, file);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn older_and_hand_written_files_still_load() {
        // A bare list, no "mods" (presets written before mods were saved), fields this version
        // doesn't know, spaces around names, a repeated name.
        let old = serde_json::json!([
            {"name": " Rush ", "rules": {"cash": 500}, "map": "MonkeyMeadow"},
            {"name": "Slow", "rules": {"cash": 100, "from_a_newer_version": true}, "mods": ["a"], "colour": "red"},
            {"name": "Rush", "rules": {"cash": 1}},
        ]);
        let (p, dropped) = Presets::from_value(old);
        assert_eq!(dropped, 1, "the repeated name");
        assert_eq!(p.list[0], setup("Rush", 500, &[]));
        assert_eq!((p.list[1].name.as_str(), p.list[1].rules.cash, p.list[1].mods.len()), ("Slow", 100, 1));
        assert_eq!(p.selected, None);
        // The current form with a selected preset, and an empty file object.
        let (p, dropped) = Presets::from_value(serde_json::json!({"list": [{"name": "A", "rules": {}, "mods": []}], "selected": "A"}));
        assert_eq!((p.selected.as_deref(), dropped), (Some("A"), 0));
        assert_eq!(Presets::from_value(serde_json::json!({})), (Presets::default(), 0));
        assert_eq!(Presets::from_value(serde_json::json!("text")).1, 1);
    }

    #[test]
    fn a_failed_save_keeps_the_previous_file() {
        let root = temp("failed-save");
        let mut p = Presets::default();
        p.save_new(setup("Kept", 1, &[])).unwrap();
        p.save(&root).unwrap();
        // The temporary file's name taken by a folder: the write fails before the swap.
        std::fs::create_dir_all(root.join("custom_presets.json.tmp")).unwrap();
        p.save_new(setup("Lost", 2, &[])).unwrap();
        assert!(p.save(&root).is_err());
        assert_eq!(Presets::load(&root).list, vec![setup("Kept", 1, &[])]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A preset with every rule and slider off its default, two mods' settings and a custom map.
    fn everything() -> Preset {
        let mut rules = Challenge {
            towers: vec![rrbtd6_coop::ChallengeTower { tower: "DartMonkey".into(), max: 3, blocked: [1, 0, 5] },
                rrbtd6_coop::ChallengeTower { tower: rrbtd6_coop::CHOSEN_HERO.into(), max: -1, blocked: [0; 3] }],
            max_towers: 20, max_paragons: 0, bloon_speed: 150, moab_speed: 75, bloon_health: 2000, moab_health: 5, regrow_rate: 1500,
            ability_cooldown: 5, removable_cost: rrbtd6_coop::REMOVABLE_DISABLED, all_camo: true, all_regen: true, disable_mk: true,
            disable_selling: true, disable_powers: true, no_continues: true, cash: 9_999_999, lives: 1, max_lives: 1, start_round: 6,
            end_round: 300, special: 2, special_amount: 40, round_sets: vec!["AlternateRoundSet".into()], ..Default::default()
        };
        rules.mod_settings.insert("ultimate-crosspathing".into(), [("max_tiers".to_owned(), 9.0), ("paths".to_owned(), 3.0)].into_iter().collect());
        rules.mod_settings.insert("versus-lanes".into(), [("lane_cash".to_owned(), 0.25)].into_iter().collect());
        assert!(rules.valid());
        Preset { name: "Everything".into(), rules, map: "custommap:ABC123".into(), mods: vec!["ultimate-crosspathing".into(), "versus-lanes".into()] }
    }

    #[test]
    fn every_rule_and_mod_setting_round_trips_unchanged() {
        let root = temp("everything");
        let mut p = Presets::default();
        p.save_new(everything()).unwrap();
        p.save_new(setup("Plain", 650, &[])).unwrap();
        p.apply("Everything").unwrap();
        p.save(&root).unwrap();
        let first = std::fs::read(path(&root)).unwrap();
        let mut back = Presets::load(&root);
        assert_eq!(back, p);
        assert_eq!(back.apply("Everything").unwrap(), everything());
        // Saving what was loaded writes the same file again (nothing drifts across saves).
        back.save(&root).unwrap();
        assert_eq!(std::fs::read(path(&root)).unwrap(), first);
        // A preset without mod settings writes none (files stay readable by older versions).
        let plain: serde_json::Value = serde_json::from_slice(&first).unwrap();
        assert!(plain["list"][1]["rules"].get("mod_settings").is_none(), "{plain}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn old_files_load_without_mod_settings_and_keep_them_out() {
        // Before mod settings were saved with presets (and before "mods"): rules with no
        // "mod_settings" key, in a bare list.
        let root = temp("old-mod-settings");
        std::fs::write(path(&root), br#"[{"name": "Old", "rules": {"cash": 800, "all_camo": true}, "map": "Logs"}]"#).unwrap();
        let mut p = Presets::load(&root);
        let old = p.apply("Old").unwrap();
        assert!(old.rules.mod_settings.is_empty() && old.mods.is_empty());
        assert_eq!((old.rules.cash, old.rules.all_camo, old.rules.bloon_speed), (800, true, 100));
        // No ".damaged" copy for a file that read fully.
        assert!(!crate::save_file::damaged_copy(&path(&root)).exists());
        // Saved again: the current form, still without a mod_settings key.
        p.save(&root).unwrap();
        let text = std::fs::read_to_string(path(&root)).unwrap();
        assert!(text.contains("\"selected\"") && !text.contains("mod_settings"), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_newer_files_match_flags_dont_stop_it_loading() {
        // A file from a version that saves more per match (Double Cash / Fast Track flags, next to
        // the rules or in them): this version keeps every preset and the mod settings it knows.
        let mut newer = serde_json::to_value(everything()).unwrap();
        newer["double_cash"] = true.into();
        newer["fast_track"] = true.into();
        newer["rules"]["double_cash"] = true.into();
        newer["rules"]["fast_track"] = true.into();
        newer["rules"]["mod_settings"]["versus-lanes"]["new_key"] = 2.into();
        let (p, dropped) = Presets::from_value(serde_json::json!({"list": [newer], "selected": "Everything", "version": 9}));
        assert_eq!(dropped, 0);
        let mut want = everything();
        want.rules.mod_settings.get_mut("versus-lanes").unwrap().insert("new_key".into(), 2.0);
        assert_eq!((p.list.as_slice(), p.selected.as_deref()), (std::slice::from_ref(&want), Some("Everything")));
    }

    #[test]
    fn bad_mod_settings_lose_only_that_preset() {
        // A hand edit that put text where a number goes, or a setting outside a mod's map.
        let root = temp("bad-mod-settings");
        let good = serde_json::to_value(everything()).unwrap();
        let file = serde_json::json!({"list": [
            {"name": "Text", "rules": {"mod_settings": {"m": {"k": "nine"}}}},
            good,
            {"name": "Flat", "rules": {"mod_settings": {"m": 9}}},
        ]});
        std::fs::write(path(&root), serde_json::to_vec(&file).unwrap()).unwrap();
        let p = Presets::load(&root);
        assert_eq!(p.list, vec![everything()]);
        // The whole file is kept aside, so the two left out can still be fixed by hand.
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(crate::save_file::damaged_copy(&path(&root))).unwrap()).unwrap();
        assert_eq!(kept, file);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_mods_are_split_into_downloadable_and_unavailable() {
        let preset = setup("Mods", 1, &["have", "listed", "gone"]);
        let m = missing(&preset, &["have".into()], &["listed".into(), "other".into()]);
        assert_eq!(m, Missing { downloadable: vec!["listed".into()], unavailable: vec!["gone".into()] });
        assert_eq!(missing(&preset, &["have".into(), "listed".into(), "gone".into()], &[]), Missing::default());
    }
}

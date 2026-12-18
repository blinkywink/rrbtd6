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
        crate::save_file::load_json(&path(root)).unwrap_or_default()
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
        let at = self.at(&setup.name).ok_or(Refused::Unknown)?;
        self.selected = Some(setup.name.clone());
        self.list[at] = setup;
        Ok(())
    }
    /// Applies `name`: the preset to load into the editor; it becomes the selected one.
    pub fn apply(&mut self, name: &str) -> Option<Preset> {
        let p = self.get(name)?.clone();
        self.selected = Some(p.name.clone());
        Some(p)
    }
    /// Save on the selected preset: the current setup written into it.
    pub fn update_selected(&mut self, rules: Challenge, map: String, mods: Vec<String>) -> Result<(), Refused> {
        let name = self.selected.clone().ok_or(Refused::Unknown)?;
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

    #[test]
    fn missing_mods_are_split_into_downloadable_and_unavailable() {
        let preset = setup("Mods", 1, &["have", "listed", "gone"]);
        let m = missing(&preset, &["have".into()], &["listed".into(), "other".into()]);
        assert_eq!(m, Missing { downloadable: vec!["listed".into()], unavailable: vec!["gone".into()] });
        assert_eq!(missing(&preset, &["have".into(), "listed".into(), "gone".into()], &[]), Missing::default());
    }
}

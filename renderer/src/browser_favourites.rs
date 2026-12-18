//! Local Content Browser favourites. Keep a snapshot so Library works even
//! when the item's original online page hasn't been fetched this session.
use crate::{
    community_index::{Item, Kind},
    community_mods::Listed,
};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Favourites {
    pub mods: BTreeMap<String, Listed>,
    challenges: BTreeMap<String, Item>,
    maps: BTreeMap<String, Item>,
}

impl Favourites {
    pub fn load(root: &Path) -> Self {
        // (A damaged file is kept as community_favourites.damaged.json; the list starts empty.)
        let mut saved: Self = crate::save_file::load_json(&root.join("community_favourites.json")).unwrap_or_default();
        saved
            .mods
            .retain(|k, v| k == &v.id && Kind::Mods.valid_id(k));
        saved
            .maps
            .retain(|k, v| k == &v.id && Kind::Maps.valid_id(k));
        saved
            .challenges
            .retain(|k, v| k == &v.id && Kind::Challenges.valid_id(k));
        saved
    }

    fn save(&self, root: &Path) -> std::io::Result<()> {
        crate::save_file::write_json(&root.join("community_favourites.json"), self)
    }

    pub fn items(&self, maps: bool) -> &BTreeMap<String, Item> {
        if maps { &self.maps } else { &self.challenges }
    }

    pub fn toggle_item(&mut self, root: &Path, maps: bool, item: &Item) -> std::io::Result<()> {
        let rows = if maps {
            &mut self.maps
        } else {
            &mut self.challenges
        };
        if rows.remove(&item.id).is_none() {
            rows.insert(item.id.clone(), item.clone());
        }
        self.save(root)
    }

    pub fn toggle_mod(&mut self, root: &Path, item: &Listed) -> std::io::Result<()> {
        if self.mods.remove(&item.id).is_none() {
            self.mods.insert(item.id.clone(), item.clone());
        }
        self.save(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_cards_are_scoped_to_their_tab_and_survive_reopen() {
        let root = std::env::temp_dir().join(format!("td6-favourites-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let raw = serde_json::json!({"id":"ABCDEFG","name":"Example"});
        let item: Item = serde_json::from_value(raw.clone()).unwrap();
        let listed: Listed = serde_json::from_value(raw).unwrap();
        let mut fav = Favourites::default();
        fav.toggle_item(&root, true, &item).unwrap();
        fav.toggle_mod(&root, &listed).unwrap();
        let mut saved = Favourites::load(&root);
        assert_eq!(saved.mods["ABCDEFG"], listed);
        assert!(saved.items(false).is_empty());
        assert_eq!(saved.items(true)["ABCDEFG"], item);
        saved.toggle_item(&root, true, &item).unwrap();
        assert!(Favourites::load(&root).items(true).is_empty());
        std::fs::remove_file(root.join("community_favourites.json")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn a_damaged_favourites_file_starts_empty_keeps_the_damage_and_saves_again() {
        use crate::save_file::{damaged_copy, tests::{folder, DAMAGE}};
        for damage in DAMAGE {
            let root = folder("favourites");
            let file = root.join("community_favourites.json");
            std::fs::write(&file, damage).unwrap();
            let mut favourites = Favourites::load(&root);
            assert!(favourites.mods.is_empty() && favourites.items(true).is_empty() && favourites.items(false).is_empty());
            assert_eq!(std::fs::read(damaged_copy(&file)).unwrap(), damage);
            let item = Item { id: "ZZZZZZZ".into(), ..Default::default() };
            favourites.toggle_item(&root, true, &item).unwrap();
            assert!(Favourites::load(&root).items(true).contains_key("ZZZZZZZ"));
            assert!(!root.join("community_favourites.json.tmp").exists());
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}

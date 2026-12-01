//! The Insta Monkey collection: the Powers page's "Insta Monkeys" tab (PowersSelectUI's
//! TopTabs/InstaTowerMenuBtn and its InstaTowerScreen), browse only: Insta Monkeys are never
//! placed or used here (DEVIATIONS.md), so its buy button and the in-game Insta menu are gone.
//! InstaTowerTypeDisplay.UpdateDisplay (VERIFIED-DISASM @0x1808d2b70): each tower's tile with its
//! total count (shown above 0), its completion border (local_profile::insta_completion), greyed
//! when never collected, NEW! when the last combination is new to the collection, the pip when
//! any is new; towers collected first, in shop order. A tower's collection (InstaTowerDisplay.Init
//! @0x1808c64b0): each combination ever collected, "a-b-c", its count above 1, greyed at 0,
//! NEW! / pip; shown flags are cleared.

use crate::local_profile::{insta_completion, InstaTower};
use crate::uitree::Node;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::Path;

const TABS: &str = "Canvas/TopTabs";
const SCREEN: &str = "Canvas/InstaTowerScreen";
const SCENE: &str = "Canvas/InstaTowerScreen/Selections/InstaMonkeyScene";
const TYPES: &str = "Canvas/InstaTowerScreen/Selections/InstaMonkeyScene/InstaMonkeyTypes/Viewport/InstaTypeContent";
const ICONS: &str = "Canvas/InstaTowerScreen/Selections/InstaMonkeyScene/InstaCollection/Viewport/InstaIconsContent";
/// The borders by completion level (<= 1 blue, 2 bronze, 3 silver, 4 gold, 5 black).
const BORDERS: [&str; 5] = ["BlueBorder", "BronzeBorder", "SilverBorder", "GoldBorder", "BlackBorder"];
const GREY: Color = Color::new(0.528, 0.528, 0.528, 1.0);

#[derive(Default)]
pub struct Collection {
    /// The Insta tab is showing (else the Powers').
    pub open: bool,
    /// The tower whose collection shows.
    tower: Option<String>,
    /// The two prototypes, taken out of the scene once.
    protos: Option<(Node, Node)>,
}

/// The tile's border index into BORDERS.
pub fn border(list: &[InstaTower]) -> usize {
    (insta_completion(list).max(1) - 1) as usize
}

impl Collection {
    /// Each frame the Powers page shows: the tabs, and the Insta screen's tiles or a tower's
    /// collection. `towers`: the shop's (id, icon, hero).
    pub fn frame(&mut self, n: &mut Node, root: &Path, towers: &[(String, Option<String>, bool)], sprites: &mut crate::ui::Sprites, loc: &HashMap<String, String>) {
        if self.protos.is_none() {
            let t = n.find(&format!("{SCREEN}/Selections/InstaMonkeyTypePrefab")).cloned();
            let c = n.find(&format!("{SCREEN}/Selections/InstaMonkeyCollectionPrefab")).cloned();
            if let (Some(t), Some(c)) = (t, c) {
                self.protos = Some((t, c));
            }
            for p in ["Selections/InstaMonkeyTypePrefab", "Selections/InstaMonkeyCollectionPrefab", "BuyInstaObj", "JewelBar",
                      "TopInfo/SubTitleBox/PageLeftBtn", "TopInfo/SubTitleBox/PageRightBtn"] {
                n.set_active(&format!("{SCREEN}/{p}"), false);
            }
        }
        let profile = crate::local_profile::get(root);
        let insta = &profile.insta_towers;
        let any_new = insta.values().flatten().any(|e| e.is_new);
        let click = is_mouse_button_pressed(MouseButton::Left);
        let (mx, my) = mouse_position();
        let hit = |n: &Node, p: &str| click && n.rect(p).is_some_and(|r| r.contains(vec2(mx, my)));
        // The tabs (a ToggleGroup): Powers or Insta Monkeys.
        if hit(n, &format!("{TABS}/InstaTowerMenuBtn")) {
            self.open = true;
            self.tower = None;
        } else if hit(n, &format!("{TABS}/PowersTitle")) {
            self.open = false;
        }
        n.set_active(&format!("{TABS}/PowersTitle/BgSelected"), !self.open);
        n.set_active(&format!("{TABS}/InstaTowerMenuBtn/BgSelected"), self.open);
        n.set_active(&format!("{TABS}/InstaTowerMenuBtn/Notify"), any_new);
        n.set_active("Canvas/PowersSelectScreen", !self.open);
        n.set_active(SCREEN, self.open);
        if !self.open {
            return;
        }
        let Some((tile, item)) = self.protos.clone() else { return };
        let name = |id: &str| loc.get(id).cloned().unwrap_or_else(|| crate::spaced(id));
        let back = &format!("{SCREEN}/CollectionViewToggle");
        n.set_active(back, self.tower.is_some());
        n.set_text(&format!("{back}/Text"), "Back");
        if self.tower.is_some() && (hit(n, back) || is_key_pressed(KeyCode::Escape)) {
            self.tower = None;
        }
        n.set_text(&format!("{SCREEN}/TopInfo/TitleBox/Title"), "Insta Monkeys");
        n.set_active(&format!("{SCENE}/InstaMonkeyTypes"), self.tower.is_none());
        n.set_active(&format!("{SCENE}/InstaCollection"), self.tower.is_some());
        let base: Vec<&(String, Option<String>, bool)> = towers.iter().filter(|t| !t.2).collect();
        match self.tower.clone() {
            None => {
                let owned = base.iter().filter(|t| insta.get(&t.0).is_some_and(|l| l.iter().any(|e| e.has_collection))).count();
                n.set_text(&format!("{SCREEN}/TopInfo/SubTitleBox/TitleTxt"), "Collection");
                n.set_text(&format!("{SCREEN}/TopInfo/SubTitleBox/Count"), &format!("{owned}/{}", base.len()));
                // (Collected towers first, the rest after, each in shop order.)
                let mut order: Vec<usize> = (0..base.len()).collect();
                order.sort_by_key(|&i| !insta.get(&base[i].0).is_some_and(|l| l.iter().any(|e| e.has_collection)));
                let mut tiles = Vec::new();
                for (k, &i) in order.iter().enumerate() {
                    let id = &base[i].0;
                    let list: &[InstaTower] = insta.get(id).map(Vec::as_slice).unwrap_or(&[]);
                    let any = list.iter().any(|e| e.has_collection);
                    let mut t = tile.clone();
                    t.name = format!("Tile{k}");
                    t.active = true;
                    t.set_text("NameTxt", &name(id));
                    if !any {
                        t.set_text_color("NameTxt", GREY);
                    }
                    let portrait = crate::menus::portrait_name(sprites, id, "000", None);
                    t.set_sprite("Icon", portrait.as_deref());
                    t.set_img_color("Icon", if any { WHITE } else { GREY });
                    let count: u64 = list.iter().map(|e| e.quantity).sum();
                    t.set_active("PowerCountIcon", count > 0);
                    t.set_text("PowerCountIcon/Text", &count.to_string());
                    let b = border(list);
                    for (j, name) in BORDERS.iter().enumerate() {
                        t.set_active(name, j == b);
                        if !any {
                            t.set_img_color(name, GREY);
                        }
                    }
                    t.set_active("Highlight", false);
                    t.set_active("CollectionNotify", any && list.last().is_some_and(|e| e.new_to_collection));
                    t.set_active("Notify", list.iter().any(|e| e.is_new));
                    tiles.push((t, any, id.clone()));
                }
                // A collected tower's tile opens its collection.
                let picked = tiles.iter().enumerate().find(|(k, (_, any, _))| *any && hit(n, &format!("{TYPES}/Tile{k}"))).map(|(_, t)| t.2.clone());
                if let Some(g) = n.find_mut(TYPES) {
                    g.children = tiles.into_iter().map(|t| t.0).collect();
                }
                if picked.is_some() {
                    self.tower = picked;
                }
            }
            Some(id) => {
                let list: Vec<InstaTower> = insta.get(&id).cloned().unwrap_or_default();
                n.set_text(&format!("{SCREEN}/TopInfo/SubTitleBox/TitleTxt"), &name(&id));
                n.set_text(&format!("{SCREEN}/TopInfo/SubTitleBox/Count"), &format!("{}/64", list.iter().filter(|e| e.has_collection).count()));
                let items: Vec<Node> = list.iter().enumerate().map(|(k, e)| {
                    let mut it = item.clone();
                    it.name = format!("Item{k}");
                    it.active = true;
                    let key = format!("{}{}{}", e.tiers[0], e.tiers[1], e.tiers[2]);
                    // TowerModel.instaIcon: "<abc>-<Tower>Insta", else the tier's portrait.
                    let icon = [format!("{key}-{id}Insta"), format!("{key}-{}{}Insta", &id[..1], id[1..].to_lowercase())].into_iter()
                        .find(|s| sprites.get(s).is_some())
                        .or_else(|| crate::menus::portrait_name(sprites, &id, &key, None));
                    it.set_sprite("Icon", icon.as_deref());
                    it.set_img_color("Icon", if e.quantity > 0 { WHITE } else { GREY });
                    it.set_text("Text", &format!("{}-{}-{}", e.tiers[0], e.tiers[1], e.tiers[2]));
                    it.set_active("InstaCountIcon", e.quantity > 1);
                    it.set_text("InstaCountIcon/Text", &e.quantity.to_string());
                    it.set_active("CollectionNotify", e.new_to_collection);
                    it.set_active("Notify", e.is_new && !e.new_to_collection);
                    it
                }).collect();
                if let Some(g) = n.find_mut(ICONS) {
                    g.children = items;
                }
                n.set_active(&format!("{SCENE}/InstaCollection/InstaMonkeyEmpty"), list.is_empty());
                // (Shown: their new flags go, as InstaTowerDisplay.Init clears them.)
                if list.iter().any(|e| e.is_new || e.new_to_collection) {
                    let _ = crate::local_profile::update(root, |p| {
                        for e in p.insta_towers.get_mut(&id).into_iter().flatten() {
                            e.is_new = false;
                            e.new_to_collection = false;
                        }
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_border_by_completion() {
        let e = |t: [u8; 3]| InstaTower { tiers: t, quantity: 1, has_collection: true, ..Default::default() };
        assert_eq!(BORDERS[border(&[])], "BlueBorder");
        assert_eq!(BORDERS[border(&[e([1, 0, 0])])], "BlueBorder");
    }
}

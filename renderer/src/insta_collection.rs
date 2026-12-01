//! The Insta Monkey collection: the Powers page's "Insta Monkeys" tab (PowersSelectUI's
//! TopTabs/InstaTowerMenuBtn and its InstaTowerScreen), browse only: Insta Monkeys are never
//! placed or used here (DEVIATIONS.md), so its buy button and the in-game Insta menu are gone.
//! InstaTowerTypeDisplay.UpdateDisplay (VERIFIED-DISASM @0x1808d2b70): each tower's tile with its
//! total count (shown above 0), its completion border (local_profile::insta_completion), greyed
//! when never collected, NEW! when the last combination is new to the collection, the pip when
//! any is new; towers collected first, in shop order. A tower's collection (InstaTowerDisplay.Init
//! @0x1808c64b0): each combination ever collected, "a-b-c", its count above 1, greyed at 0,
//! NEW! / pip; shown flags are cleared. Which combinations (InstaTowerScreen, VERIFIED-DECOMP):
//! its CollectionViewToggle (off at first) picks LoadInstaTowers (@0x1808e6fd0: the inventory,
//! those held, "n/64", InstaMonkeyEmpty when none) or LoadCollectionView (@0x1808e6790: all 64 of
//! GenerateFullTierList @0x1808c7440, each collected one's display, else a missingInstaSiloutte
//! copy with "a-b-c"); both in SortByTier's order. Back (OverrideClose @0x1808c7f20) returns to
//! the tiles.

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
    /// The prototypes (tile, collection item, missing silhouette), taken out of the scene once.
    protos: Option<(Node, Node, Node)>,
    /// CollectionViewToggle is on: every combination (else the inventory).
    full_view: bool,
}

/// InstaTowerScreen.GetHighestTier (@0x1808c77c0): the highest tier and its path (the first of
/// equals), then the highest of the other paths and its path.
fn highest(t: [u8; 3]) -> (u8, u8, u8, u8) {
    let (mut h, mut p) = (t[0], 0);
    if h < t[1] {
        h = t[1];
        p = 1;
    }
    let mut rest = 0;
    if h < t[2] {
        h = t[2];
        p = 2;
        rest = t[0];
    } else if p == 1 {
        rest = t[0];
    }
    let (mut s, mut q) = (rest, 0);
    if p != 1 {
        if rest < t[1] {
            s = t[1];
            q = 1;
        }
        if p == 2 {
            return (h, p, s, q);
        }
    }
    if s < t[2] {
        s = t[2];
        q = 2;
    }
    (h, p, s, q)
}

/// InstaTowerScreen.SortByTier (@0x1808c8510 / @0x1808c85e0): the highest tier first, then by
/// its path, then the second tier (higher first), then its path.
pub fn sort_by_tier(a: &[u8; 3], b: &[u8; 3]) -> std::cmp::Ordering {
    let (x, y) = (highest(*a), highest(*b));
    y.0.cmp(&x.0).then(x.1.cmp(&y.1)).then(y.2.cmp(&x.2)).then(x.3.cmp(&y.3))
}

/// InstaTowerScreen.GenerateFullTierList (@0x1808c7440), sorted: 0-0-0 and, for each path and
/// tier, the crosspaths the upgrade rules allow (two paths at most, one of them above tier 2).
pub fn full_tier_list() -> Vec<[u8; 3]> {
    let mut v = vec![[0u8; 3]];
    for i in 0..3 {
        let (prev, next) = ((i + 2) % 3, (i + 1) % 3);
        for t in 1..=5u8 {
            let mk = |side: usize, x: u8| {
                let mut s = [0u8; 3];
                s[i] = t;
                s[side] = x;
                s
            };
            v.push(mk(next, 0));
            if i < 2 || t > 2 {
                v.push(mk(next, 1));
                v.push(mk(next, 2));
            }
            if i < 1 || t > 2 {
                v.push(mk(prev, 1));
                v.push(mk(prev, 2));
            }
        }
    }
    v.sort_by(sort_by_tier);
    v
}

/// The tile's border index into BORDERS.
pub fn border(list: &[InstaTower]) -> usize {
    (insta_completion(list).max(1) - 1) as usize
}

impl Collection {
    /// Each frame the Powers page shows: the tabs, and the Insta screen's tiles or a tower's
    /// collection. `towers`: the shop's (id, icon, hero).
    /// `back`: the page's back (button or Escape); true when it was used here (a tower's
    /// collection back to the tiles), so the page stays.
    pub fn frame(&mut self, n: &mut Node, root: &Path, towers: &[(String, Option<String>, bool)], sprites: &mut crate::ui::Sprites, loc: &HashMap<String, String>, back: bool) -> bool {
        if self.protos.is_none() {
            let t = n.find(&format!("{SCREEN}/Selections/InstaMonkeyTypePrefab")).cloned();
            let c = n.find(&format!("{SCREEN}/Selections/InstaMonkeyCollectionPrefab")).cloned();
            let m = n.find(&format!("{SCREEN}/Selections/InstaMonkeyCollectionSiloutte")).cloned();
            if let (Some(t), Some(c), Some(m)) = (t, c, m) {
                self.protos = Some((t, c, m));
            }
            for p in ["Selections/InstaMonkeyTypePrefab", "Selections/InstaMonkeyCollectionPrefab", "Selections/InstaMonkeyCollectionSiloutte", "BuyInstaObj", "JewelBar",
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
            return false;
        }
        let Some((tile, item, missing)) = self.protos.clone() else { return false };
        let name = |id: &str| loc.get(id).cloned().unwrap_or_else(|| crate::spaced(id));
        // OverrideClose: back from a tower's collection to the tiles.
        let used_back = back && self.tower.is_some();
        if used_back {
            self.tower = None;
        }
        // The toggle shows with a tower's collection: "View Collection" / "View Inventory", its
        // ToggleImage when on, the description (CollectionSubText) with the full view.
        let toggle = &format!("{SCREEN}/CollectionViewToggle");
        n.set_active(toggle, self.tower.is_some());
        if self.tower.is_some() && hit(n, toggle) {
            self.full_view = !self.full_view;
        }
        let key = if self.full_view { "ViewInventoryButton" } else { "ViewCollectionButton" };
        let label = loc.get(key).cloned().unwrap_or_else(|| (if self.full_view { "View Inventory" } else { "View Collection" }).to_string());
        n.set_text(&format!("{toggle}/Text"), &label);
        n.set_active(&format!("{toggle}/ToggleImage"), self.full_view);
        n.set_active(&format!("{SCREEN}/TopInfo/SubTitleBox/CollectionSubText"), self.tower.is_some() && self.full_view);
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
                // The inventory: those held; the collection: every combination, its entry (any
                // quantity) or the silhouette.
                let shown: Vec<Result<&InstaTower, [u8; 3]>> = if self.full_view {
                    full_tier_list().into_iter().map(|t| list.iter().find(|e| e.tiers == t).ok_or(t)).collect()
                } else {
                    let mut held: Vec<&InstaTower> = list.iter().filter(|e| e.quantity > 0).collect();
                    held.sort_by(|a, b| sort_by_tier(&a.tiers, &b.tiers));
                    held.into_iter().map(Ok).collect()
                };
                let count = if self.full_view { list.len() } else { shown.len() };
                n.set_text(&format!("{SCREEN}/TopInfo/SubTitleBox/Count"), &format!("{count}/64"));
                let items: Vec<Node> = shown.iter().enumerate().map(|(k, e)| {
                    let e = match e {
                        Ok(e) => *e,
                        Err(t) => {
                            let mut it = missing.clone();
                            it.name = format!("Item{k}");
                            it.active = true;
                            it.set_text("Text", &format!("{}-{}-{}", t[0], t[1], t[2]));
                            return it;
                        }
                    };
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
                n.set_active(&format!("{SCENE}/InstaCollection/InstaMonkeyEmpty"), shown.is_empty());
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
        used_back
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

    #[test]
    fn full_tier_list_is_every_valid_combination() {
        let list = full_tier_list();
        assert_eq!(list.len(), 64);
        let mut want = Vec::new();
        for a in 0..=5u8 {
            for b in 0..=5u8 {
                for c in 0..=5u8 {
                    let t = [a, b, c];
                    if t.iter().filter(|&&x| x > 0).count() <= 2 && t.iter().filter(|&&x| x > 2).count() <= 1 {
                        want.push(t);
                    }
                }
            }
        }
        let mut got = list.clone();
        got.sort();
        assert_eq!(got, want, "the crosspath rule's 64, each once");
        // SortByTier: the highest tier first, by its path, then the second tier (higher first).
        assert_eq!(&list[..6], &[[5, 2, 0], [5, 0, 2], [5, 1, 0], [5, 0, 1], [5, 0, 0], [2, 5, 0]]);
        assert_eq!(&list[57..], &[[1, 1, 0], [1, 0, 1], [1, 0, 0], [0, 1, 1], [0, 1, 0], [0, 0, 1], [0, 0, 0]]);
    }

    #[test]
    fn highest_tier_tuple() {
        assert_eq!(highest([0, 0, 0]), (0, 0, 0, 0));
        assert_eq!(highest([2, 0, 4]), (4, 2, 2, 0));
        assert_eq!(highest([0, 3, 2]), (3, 1, 2, 2));
        assert_eq!(highest([2, 2, 0]), (2, 0, 2, 1));
        assert_eq!(highest([1, 0, 1]), (1, 0, 1, 2));
    }
}

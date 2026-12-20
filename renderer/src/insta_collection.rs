//! The Insta Monkey collection: the Powers page's "Insta Monkeys" tab (PowersSelectUI's
//! TopTabs/InstaTowerMenuBtn and its InstaTowerScreen), browse only: Insta Monkeys are never
//! placed or used here (DEVIATIONS.md), so its buy button and the in-game Insta menu are gone.
//! InstaTowerTypeDisplay.UpdateDisplay (VERIFIED-DECOMP 58.2 @0x180c053f0): each tower's tile with
//! its total count (shown above 0), its completion border (local_profile::insta_completion);
//! without hasCollectionOrInventory its icon and border use disabledMaterial (GrayscaleUI), its
//! name textColorDisabled and it can't be picked; NEW! when the last combination is new to the
//! collection, the pip when any is new; towers with one first, in shop order. A tower's
//! collection (InstaTowerDisplay.Init @0x180bdea20): each combination ever collected, "a-b-c",
//! TowerModel.instaIcon (game.json tiers' insta_icon), its count above 1, GrayscaleUI at 0,
//! NEW! / pip; shown flags are cleared. Which combinations (InstaTowerScreen, VERIFIED-DECOMP):
//! its CollectionViewToggle (off at first) picks LoadInstaTowers (@0x1808e6fd0: the inventory,
//! those held, "n/64", InstaMonkeyEmpty when none) or LoadCollectionView (@0x1808e6790: all 64 of
//! GenerateFullTierList @0x1808c7440, each collected one's display, else a missingInstaSiloutte
//! copy with "a-b-c"); both in SortByTier's order. Back (OverrideClose @0x1808c7f20) returns to
//! the tiles.

use crate::local_profile::{insta_completion, InstaTower};
use crate::uitree::Node;
use macroquad::prelude::*;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

const TABS: &str = "Canvas/TopTabs";
const SCREEN: &str = "Canvas/InstaTowerScreen";
const SCENE: &str = "Canvas/InstaTowerScreen/Selections/InstaMonkeyScene";
const TYPES: &str = "Canvas/InstaTowerScreen/Selections/InstaMonkeyScene/InstaMonkeyTypes/Viewport/InstaTypeContent";
const ICONS: &str = "Canvas/InstaTowerScreen/Selections/InstaMonkeyScene/InstaCollection/Viewport/InstaIconsContent";
/// The borders by completion level (<= 1 blue, 2 bronze, 3 silver, 4 gold, 5 black).
const BORDERS: [&str; 5] = ["BlueBorder", "BronzeBorder", "SilverBorder", "GoldBorder", "BlackBorder"];
const GREY: Color = Color::new(0.528, 0.528, 0.528, 1.0);
/// PowersTitleSubInIdle anchored y for SubTitleBox inside TopInfo.
const SUBTITLE_Y: f32 = 134.0;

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
    /// Ordered tower IDs matching the tile grid (used for PageLeftBtn / PageRightBtn).
    order: Vec<String>,
    /// Cached stamp for InstaTypeContent rebuilds.
    built_types: Option<u64>,
    /// Cached `(tower_id, full_view, stamp)` for InstaIconsContent rebuilds.
    built_icons: Option<(String, bool, u64)>,
    /// Request to snap InstaMonkeyTypes / InstaCollection scroll back to top.
    reset_scroll: bool,
    /// PowersSelectUI runtime animators extracted once for PowersTitle & Gold/Black border sparkles.
    title_runtime: Option<serde_json::Value>,
    title_anim: Option<(&'static str, f64)>,
    glint_runtime: Option<(serde_json::Value, f64)>,
    sparkle_runtime: Option<(serde_json::Value, f64)>,
    initialized: bool,
    /// CollectionSubText's alpha (descColor.a, UpdateTextFade); None until first shown.
    desc_alpha: Option<f32>,
    /// Each tower's TowerModel.instaIcon by tier key ("205"), from game.json's tiers.
    icons: HashMap<String, HashMap<String, String>>,
}

fn insta_stamp(insta: &std::collections::BTreeMap<String, Vec<InstaTower>>, include_flags: bool) -> u64 {
    let mut h = DefaultHasher::new();
    for (k, entries) in insta {
        k.hash(&mut h);
        for e in entries {
            e.tiers.hash(&mut h);
            e.quantity.hash(&mut h);
            e.has_collection.hash(&mut h);
            if include_flags {
                e.is_new.hash(&mut h);
                e.new_to_collection.hash(&mut h);
            }
        }
    }
    h.finish()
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

/// RRBTD6_INSTA_SAMPLE's collection: Dart Monkey with held, used-up and new ones; a few
/// towers at each completion border; the rest never collected.
fn autotest_sample() -> std::collections::BTreeMap<String, Vec<InstaTower>> {
    let e = |t: [u8; 3], quantity: u64, is_new: bool, new_to_collection: bool| InstaTower { tiers: t, quantity, is_new, new_to_collection, has_collection: true };
    let mut m = std::collections::BTreeMap::new();
    m.insert("DartMonkey".to_owned(), vec![e([0, 0, 0], 2, false, false), e([2, 0, 5], 1, false, false), e([0, 3, 2], 0, false, false),
                                         e([1, 2, 0], 1, true, false), e([5, 2, 0], 3, true, true)]);
    m.insert("BoomerangMonkey".to_owned(), vec![e([1, 0, 0], 1, false, false)]);
    let full = full_tier_list();
    for (id, top) in [("TackShooter", 2u8), ("IceMonkey", 3), ("NinjaMonkey", 4), ("SuperMonkey", 5)] {
        m.insert(id.to_owned(), full.iter().filter(|t| *t.iter().max().unwrap() <= top).map(|&t| e(t, 1, false, false)).collect());
    }
    m
}

/// InstaTowerTypeDisplay.hasCollectionOrInventory: any entry, or any held.
fn has_any(list: &[InstaTower]) -> bool {
    !list.is_empty() || list.iter().any(|e| e.quantity > 0)
}

/// The tile's border index into BORDERS.
pub fn border(list: &[InstaTower]) -> usize {
    (insta_completion(list).max(1) - 1) as usize
}

impl Collection {
    pub fn with_icons(icons: HashMap<String, HashMap<String, String>>) -> Self {
        Self { icons, ..Default::default() }
    }

    pub fn take_scroll_reset(&mut self) -> bool {
        std::mem::take(&mut self.reset_scroll)
    }

    /// Each frame the Powers page shows: the tabs, and the Insta screen's tiles or a tower's
    /// collection. `towers`: the shop's (id, icon, hero).
    /// `back`: the page's back (button or Escape); true when it was used here (a tower's
    /// collection back to the tiles), so the page stays.
    pub fn frame(&mut self, n: &mut Node, root: &Path, towers: &[(String, Option<String>, bool)], sprites: &mut crate::ui::Sprites, loc: &HashMap<String, String>, pointer: Option<Vec2>, back: bool) -> bool {
        if self.protos.is_none() {
            let t = n.find(&format!("{SCREEN}/Selections/InstaMonkeyTypePrefab")).cloned();
            let c = n.find(&format!("{SCREEN}/Selections/InstaMonkeyCollectionPrefab")).cloned();
            let m = n.find(&format!("{SCREEN}/Selections/InstaMonkeyCollectionSiloutte")).cloned();
            if let (Some(t), Some(c), Some(m)) = (t, c, m) {
                self.protos = Some((t, c, m));
            }
            for p in ["Selections/InstaMonkeyTypePrefab", "Selections/InstaMonkeyCollectionPrefab", "Selections/InstaMonkeyCollectionSiloutte", "BuyInstaObj", "JewelBar",
                      "TopInfo/SubTitleBox/PageLeftBtn/Jewel", "TopInfo/SubTitleBox/PageRightBtn/Jewel"] {
                n.set_active(&format!("{SCREEN}/{p}"), false);
            }
            // Clip both Insta grids to their Viewport rect (PowersSelectUI leaves Viewport without
            // a RectMask2D component, so scrolled tiles would climb over TopTabs / SubTitleBox).
            for vp in [format!("{SCENE}/InstaMonkeyTypes/Viewport"), format!("{SCENE}/InstaCollection/Viewport")] {
                if let Some(v) = n.find_mut(&vp) {
                    v.clip = true;
                }
            }
            if let Some(rt) = std::fs::read_to_string(root.join("ui/runtime/PowersSelectUI.json")).ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
                let animators = rt["animators"].as_array();
                if let Some(a) = animators.into_iter().flatten().find(|a| a["controller"].as_str() == Some("PowersTitle")) {
                    self.title_runtime = Some(serde_json::json!({"animators": [a]}));
                }
                let tile_fx = |ctrl: &str, clip_name: &str| -> Option<(serde_json::Value, f64)> {
                    let mut a = animators.into_iter().flatten().find(|a| a["controller"].as_str() == Some(ctrl))?.clone();
                    let prefix = format!("{SCREEN}/Selections/InstaMonkeyTypePrefab/");
                    let mut dur = 1.0f64;
                    for clip in a["clips"].as_array_mut().into_iter().flatten() {
                        if clip["name"].as_str() == Some(clip_name) {
                            dur = (clip["stop"].as_f64().unwrap_or(0.0) - clip["start"].as_f64().unwrap_or(0.0)).max(1e-3);
                        }
                        for b in clip["bindings"].as_array_mut().into_iter().flatten() {
                            if let Some(p) = b["path"].as_str()
                                && let Some(rel) = p.strip_prefix(&prefix) {
                                    b["path"] = serde_json::Value::String(rel.to_owned());
                                }
                        }
                    }
                    Some((serde_json::json!({"animators": [a]}), dur))
                };
                self.glint_runtime = tile_fx("InstaGlintVfxAnimation", "Instasparkleglints");
                self.sparkle_runtime = tile_fx("InstaSparkleVfxAnimation", "Instasparkletrail");
            }
        }
        if !self.initialized {
            self.initialized = true;
            if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
                if std::env::var_os("RRBTD6_INSTA_OPEN").is_some() {
                    self.open = true;
                }
                if let Ok(t) = std::env::var("RRBTD6_INSTA_TOWER")
                    && !t.is_empty() {
                        self.open = true;
                        self.tower = Some(t);
                    }
                if std::env::var_os("RRBTD6_INSTA_FULL").is_some() {
                    self.full_view = true;
                }
                self.reset_scroll = true;
            }
        }
        let profile = crate::local_profile::get(root);
        // RRBTD6_AUTOTEST + RRBTD6_INSTA_SAMPLE: a fixed collection for screenshots (the
        // profile on disk is left alone).
        let sample = (std::env::var_os("RRBTD6_AUTOTEST").is_some() && std::env::var_os("RRBTD6_INSTA_SAMPLE").is_some()).then(autotest_sample);
        let insta = sample.as_ref().unwrap_or(&profile.insta_towers);
        let hit = |n: &Node, p: &str| pointer.is_some_and(|pt| n.rect(p).is_some_and(|r| r.contains(pt)));
        // The tabs (a ToggleGroup): Powers or Insta Monkeys (only shown on the top level, when
        // no tower's SubTitleBox has slid into the header).
        if self.tower.is_none() {
            if hit(n, &format!("{TABS}/InstaTowerMenuBtn")) {
                if !self.open {
                    self.reset_scroll = true;
                }
                self.open = true;
                self.tower = None;
                self.built_icons = None;
            } else if hit(n, &format!("{TABS}/PowersTitle")) {
                if self.open {
                    self.reset_scroll = true;
                }
                self.open = false;
                self.tower = None;
                self.built_icons = None;
            }
        }
        n.set_active(TABS, !self.open || (self.tower.is_none() && self.title_anim.is_none()));
        n.set_active(&format!("{TABS}/PowersTitle/BgSelected"), !self.open);
        n.set_active(&format!("{TABS}/InstaTowerMenuBtn/BgSelected"), self.open);
        n.set_active(&format!("{TABS}/InstaTowerMenuBtn/Notify"), false);
        // Keep PowersSelectScreen (and its Border/Top chrome) active; hide SafeArea (the powers
        // grid, side panel and info button) while the Insta tab is open.
        n.set_active("Canvas/PowersSelectScreen", true);
        n.set_active("Canvas/PowersSelectScreen/SafeArea", !self.open);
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
            self.built_icons = None;
            self.reset_scroll = true;
            if self.title_runtime.is_some() {
                self.title_anim = Some(("PowersTitleSubOut", get_time()));
            }
        }
        // The toggle shows with a tower's collection: "View Collection" / "View Inventory", its
        // ToggleImage when on, the description (CollectionSubText) with the full view.
        let toggle = &format!("{SCREEN}/CollectionViewToggle");
        n.set_active(toggle, self.tower.is_some());
        if self.tower.is_some() && hit(n, toggle) {
            self.full_view = !self.full_view;
            self.reset_scroll = true;
        }
        let key = if self.full_view { "ViewInventoryButton" } else { "ViewCollectionButton" };
        let label = loc.get(key).cloned().unwrap_or_else(|| (if self.full_view { "View Inventory" } else { "View Collection" }).to_string());
        n.set_text(&format!("{toggle}/Text"), &label);
        n.set_active(&format!("{toggle}/ToggleImage"), self.full_view);
        // PowersTitle animator: SubTitleBox slides down from y=600 (PowersTitleDefault, hidden) to
        // y=134 (PowersTitleSubInIdle) when a tower's collection opens, and TopTabs hides.
        let subtitle = format!("{SCREEN}/TopInfo/SubTitleBox");
        if let (Some(rt), Some((clip, began))) = (&self.title_runtime, self.title_anim) {
            if crate::frontend::apply_animation(n, rt, "PowersTitle", clip, Some((get_time() - began) as f32)) {
                self.title_anim = None;
            }
        } else {
            n.set_active(&subtitle, self.tower.is_some());
            if let Some(box_node) = n.find_mut(&subtitle) {
                box_node.rt.pos.y = SUBTITLE_Y;
            }
        }
        n.set_active(&format!("{subtitle}/PageLeftBtn"), self.tower.is_some() || self.title_anim.is_some());
        n.set_active(&format!("{subtitle}/PageRightBtn"), self.tower.is_some() || self.title_anim.is_some());
        n.set_active(&format!("{subtitle}/CollectionSubText"), self.tower.is_some() && self.full_view);
        // UpdateTextFade (@0x180be1230): with the full view, collectionViewDescTxt fades out over
        // descTxtFadeTime (0.4 s) while the grid's verticalNormalizedPosition is below 0.99, back in at the top.
        if self.tower.is_some() && self.full_view {
            let desc = format!("{subtitle}/CollectionSubText");
            let normalized = match (n.rect(ICONS), n.rect(&format!("{SCENE}/InstaCollection/Viewport"))) {
                (Some(c), Some(v)) if c.h > v.h => 1.0 - ((v.y - c.y) / (c.h - v.h)).clamp(0.0, 1.0),
                _ => 1.0,
            };
            if let Some(t) = n.find_mut(&desc).and_then(|d| d.txt.as_mut()) {
                let a = self.desc_alpha.unwrap_or(t.color.a);
                let step = get_frame_time() / 0.4;
                let a = if normalized < 0.99 { (a - step).max(0.0) } else { (a + step).min(1.0) };
                self.desc_alpha = Some(a);
                t.color.a = a;
            }
        }
        n.set_active(&format!("{SCENE}/InstaMonkeyTypes"), self.tower.is_none());
        n.set_active(&format!("{SCENE}/InstaCollection"), self.tower.is_some());
        let base: Vec<&(String, Option<String>, bool)> = towers.iter().filter(|t| !t.2).collect();
        // Keep the sorted tile order up to date for both the grid and PageLeftBtn / PageRightBtn.
        let mut order_indices: Vec<usize> = (0..base.len()).collect();
        // UpdateTypesCounts (@0x180be1340): ordered by hasCollectionOrInventory (<>c b__41_0).
        order_indices.sort_by_key(|&i| !has_any(insta.get(&base[i].0).map(Vec::as_slice).unwrap_or(&[])));
        self.order = order_indices.iter().map(|&i| base[i].0.clone()).collect();
        if self.tower.is_some() && !self.order.is_empty() {
            let step = if hit(n, &format!("{subtitle}/PageLeftBtn/Button")) {
                Some(self.order.len() - 1)
            } else if hit(n, &format!("{subtitle}/PageRightBtn/Button")) {
                Some(1)
            } else {
                None
            };
            if let Some(delta) = step {
                let cur = self.tower.as_ref().and_then(|id| self.order.iter().position(|x| x == id)).unwrap_or(0);
                self.tower = Some(self.order[(cur + delta) % self.order.len()].clone());
                self.built_icons = None;
                self.reset_scroll = true;
            }
        }
        match self.tower.clone() {
            None => {
                // Tiles: click any tile to inspect that monkey's Instas or 64-collection view
                // (ignore tiles scrolled behind TopTabs outside the grid viewport).
                let in_viewport = pointer.is_none_or(|pt| n.in_view(&format!("{SCENE}/InstaMonkeyTypes/Viewport"), pt));
                // (selectButton is enabled only with hasCollectionOrInventory.)
                let picked = in_viewport.then(|| (0..self.order.len()).find(|k| hit(n, &format!("{TYPES}/Tile{k}"))).map(|k| self.order[k].clone())).flatten()
                    .filter(|id| has_any(insta.get(id).map(Vec::as_slice).unwrap_or(&[])));
                let stamp = insta_stamp(insta, true) ^ (self.order.len() as u64).rotate_left(17);
                if self.built_types != Some(stamp) {
                    self.built_types = Some(stamp);
                    let mut tiles = Vec::with_capacity(self.order.len());
                    for (k, id) in self.order.iter().enumerate() {
                        // InstaTowerTypeDisplay.UpdateDisplay (@0x180c053f0).
                        let list: &[InstaTower] = insta.get(id).map(Vec::as_slice).unwrap_or(&[]);
                        let any = has_any(list);
                        let mut t = tile.clone();
                        t.name = format!("Tile{k}");
                        t.active = true;
                        t.set_text("NameTxt", &name(id));
                        // nameTxt: textColorDisabled without a collection, else white.
                        t.set_text_color("NameTxt", if any { WHITE } else { GREY });
                        let shop_icon = base.iter().find(|entry| &entry.0 == id).and_then(|entry| entry.1.as_deref());
                        let portrait = crate::menus::portrait_name(sprites, id, "000", None)
                            .or_else(|| shop_icon.map(|s| s.strip_suffix(".png").unwrap_or(s).to_owned()).filter(|s| sprites.get(s).is_some()));
                        t.set_active("Icon", portrait.is_some());
                        t.set_sprite("Icon", portrait.as_deref());
                        // icon and the border: disabledMaterial (GrayscaleUI) without a collection.
                        t.set_img_gray("Icon", !any);
                        let count: u64 = list.iter().map(|e| e.quantity).sum();
                        t.set_active("PowerCountIcon", count > 0);
                        t.set_text("PowerCountIcon/Text", &count.to_string());
                        let b = border(list);
                        for (j, name) in BORDERS.iter().enumerate() {
                            t.set_active(name, j == b);
                            t.set_img_gray(name, j == b && !any);
                        }
                        t.set_active("Highlight", false);
                        // newNotify: any isNew; newToCollectionNotify: the last one's isNewToCollection.
                        t.set_active("Notify", list.iter().any(|e| e.is_new));
                        t.set_active("CollectionNotify", any && list.last().is_some_and(|e| e.new_to_collection));
                        tiles.push(t);
                    }
                    if let Some(g) = n.find_mut(TYPES) {
                        g.children = tiles;
                    }
                }
                if self.glint_runtime.is_some() || self.sparkle_runtime.is_some() {
                    let t = get_time();
                    if let Some(g) = n.find_mut(TYPES) {
                        for tile_node in &mut g.children {
                            if tile_node.find("GoldBorder").is_some_and(|b| b.active) {
                                if let Some((rt, len)) = &self.glint_runtime {
                                    crate::frontend::apply_animation(tile_node, rt, "InstaGlintVfxAnimation", "Instasparkleglints", Some(t.rem_euclid(*len) as f32));
                                }
                            } else if tile_node.find("BlackBorder").is_some_and(|b| b.active)
                                && let Some((rt, len)) = &self.sparkle_runtime {
                                    crate::frontend::apply_animation(tile_node, rt, "InstaSparkleVfxAnimation", "Instasparkletrail", Some(t.rem_euclid(*len) as f32));
                                }
                        }
                    }
                }
                if picked.is_some() {
                    self.tower = picked;
                    self.built_icons = None;
                    self.reset_scroll = true;
                    if self.title_runtime.is_some() {
                        self.title_anim = Some(("PowersTitleSubIn", get_time()));
                    }
                }
            }
            Some(id) => {
                let list: Vec<InstaTower> = insta.get(&id).cloned().unwrap_or_default();
                n.set_text(&format!("{subtitle}/TitleTxt"), &name(&id));
                // Include quantity/collection state (excluding is_new so clearing new flags for the
                // next visit does not strip badges mid-frame on frame F+1).
                let stamp = insta_stamp(insta, false);
                let cache_key = (id.clone(), self.full_view, stamp);
                if self.built_icons.as_ref() != Some(&cache_key) {
                    self.built_icons = Some(cache_key);
                    let shown: Vec<Result<&InstaTower, [u8; 3]>> = if self.full_view {
                        full_tier_list().into_iter().map(|t| list.iter().find(|e| e.tiers == t).ok_or(t)).collect()
                    } else {
                        let mut held: Vec<&InstaTower> = list.iter().filter(|e| e.quantity > 0).collect();
                        held.sort_by(|a, b| sort_by_tier(&a.tiers, &b.tiers));
                        held.into_iter().map(Ok).collect()
                    };
                    let count = if self.full_view { list.len() } else { shown.len() };
                    n.set_text(&format!("{subtitle}/Count"), &format!("{count}/64"));
                    let empty = shown.is_empty();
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
                        // InstaTowerDisplay.Init (@0x180bdea20): "a-b-c", GetTower(id, a, b, c).instaIcon,
                        // the count above 1, GrayscaleUI at 0, newNotify for a new one already in
                        // the collection, newToCollectionNotify for one new to it.
                        let key = format!("{}{}{}", e.tiers[0], e.tiers[1], e.tiers[2]);
                        let icon = self.icons.get(&id).and_then(|m| m.get(&key)).cloned().filter(|s| sprites.get(s).is_some())
                            .or_else(|| crate::menus::portrait_name(sprites, &id, &key, None));
                        it.set_active("Icon", icon.is_some());
                        it.set_sprite("Icon", icon.as_deref());
                        it.set_img_gray("Icon", e.quantity == 0);
                        it.set_text("Text", &format!("{}-{}-{}", e.tiers[0], e.tiers[1], e.tiers[2]));
                        it.set_active("InstaCountIcon", e.quantity > 1);
                        it.set_text("InstaCountIcon/Text", &e.quantity.to_string());
                        it.set_active("Notify", e.is_new && !e.new_to_collection);
                        it.set_active("CollectionNotify", e.new_to_collection);
                        it
                    }).collect();
                    if let Some(g) = n.find_mut(ICONS) {
                        g.children = items;
                    }
                    n.set_active(&format!("{SCENE}/InstaCollection/InstaMonkeyEmpty"), empty);
                    // (Shown: their new flags go, as InstaTowerDisplay.Init clears them.)
                    if sample.is_none() && list.iter().any(|e| e.is_new || e.new_to_collection) {
                        let _ = crate::local_profile::update(root, |p| {
                            for e in p.insta_towers.get_mut(&id).into_iter().flatten() {
                                e.is_new = false;
                                e.new_to_collection = false;
                            }
                        });
                        // Force Types grid to reflect cleared NEW flags when returning to it.
                        self.built_types = None;
                    }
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

    #[test]
    fn insta_screen_keeps_border_positions_subtitle_and_blocks_uncollected_tiles() {
        let v: serde_json::Value = serde_json::from_str(r#"{
            "name": "Scene", "active": true, "children": [{
                "name": "Canvas", "active": true, "children": [
                    {"name": "PowersSelectScreen", "active": true, "children": [
                        {"name": "Border", "active": true},
                        {"name": "SafeArea", "active": true}
                    ]},
                    {"name": "TopTabs", "active": true, "children": [
                        {"name": "PowersTitle", "active": true, "children": [{"name": "BgSelected", "active": true}]},
                        {"name": "InstaTowerMenuBtn", "active": true, "children": [{"name": "BgSelected", "active": false}, {"name": "Notify", "active": false}]}
                    ]},
                    {"name": "InstaTowerScreen", "active": false, "children": [
                        {"name": "JewelBar", "active": true},
                        {"name": "BuyInstaObj", "active": true},
                        {"name": "CollectionViewToggle", "active": true, "children": [{"name": "ToggleImage"}, {"name": "Text"}]},
                        {"name": "TopInfo", "active": true, "children": [
                            {"name": "SubTitleBox", "active": true, "rect": {"pos": [0.0, 600.0]}, "children": [
                                {"name": "PageLeftBtn", "active": true, "children": [{"name": "Button", "active": true}, {"name": "Jewel", "active": true}]},
                                {"name": "PageRightBtn", "active": true, "children": [{"name": "Button", "active": true}, {"name": "Jewel", "active": true}]},
                                {"name": "CollectionSubText"},
                                {"name": "TitleTxt"},
                                {"name": "Count"}
                            ]}
                        ]},
                        {"name": "Selections", "active": true, "children": [
                            {"name": "InstaMonkeyTypePrefab", "children": [
                                {"name": "Icon"}, {"name": "NameTxt"}, {"name": "Highlight"},
                                {"name": "PowerCountIcon", "children": [{"name": "Text"}]},
                                {"name": "BlueBorder"}, {"name": "BronzeBorder"}, {"name": "SilverBorder"}, {"name": "GoldBorder"}, {"name": "BlackBorder"},
                                {"name": "CollectionNotify"}, {"name": "Notify"}
                            ]},
                            {"name": "InstaMonkeyCollectionPrefab", "children": [
                                {"name": "Icon"}, {"name": "Text"},
                                {"name": "InstaCountIcon", "children": [{"name": "Text"}]},
                                {"name": "CollectionNotify"}, {"name": "Notify"}
                            ]},
                            {"name": "InstaMonkeyCollectionSiloutte", "children": [{"name": "Text"}]},
                            {"name": "InstaMonkeyScene", "active": true, "children": [
                                {"name": "InstaMonkeyTypes", "active": true, "children": [
                                    {"name": "Viewport", "active": true, "children": [{"name": "InstaTypeContent", "active": true}]}
                                ]},
                                {"name": "InstaCollection", "active": false, "children": [
                                    {"name": "InstaMonkeyEmpty"},
                                    {"name": "Viewport", "active": true, "children": [{"name": "InstaIconsContent", "active": true}]}
                                ]}
                            ]}
                        ]}
                    ]}
                ]
            }]
        }"#).unwrap();
        let mut node = Node::from_json(&v);
        let tmp = std::env::temp_dir().join(format!("rrbtd6_insta_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let towers = vec![
            ("DartMonkey".to_string(), None, false),
            ("BoomerangMonkey".to_string(), None, false),
        ];
        let mut sprites = crate::ui::Sprites::new(&tmp, &[]);
        let loc = HashMap::new();
        let mut col = Collection { open: true, initialized: true, ..Default::default() };

        // Frame 1: grid view builds both tiles while keeping PowersSelectScreen (Border) active and SafeArea hidden.
        assert!(!col.frame(&mut node, &tmp, &towers, &mut sprites, &loc, None, false));
        assert!(!col.take_scroll_reset());
        assert!(node.find("Canvas/PowersSelectScreen").unwrap().active);
        assert!(!node.find("Canvas/PowersSelectScreen/SafeArea").unwrap().active);
        assert!(node.find("Canvas/TopTabs").unwrap().active);
        assert!(!node.find(&format!("{TABS}/InstaTowerMenuBtn/Notify")).unwrap().active);
        assert!(!node.find(&format!("{SCREEN}/TopInfo/SubTitleBox")).unwrap().active);
        assert_eq!(node.find(TYPES).unwrap().children.len(), 2);
        for k in 0..2 {
            assert!(!node.find(&format!("{TYPES}/Tile{k}/CollectionNotify")).unwrap().active);
            assert!(!node.find(&format!("{TYPES}/Tile{k}/Notify")).unwrap().active);
        }

        // An uncollected tower's tile can't be picked (selectButton disabled without
        // hasCollectionOrInventory); its collection opened (as the page arrows reach it) reveals
        // SubTitleBox at SUBTITLE_Y and hides TopTabs.
        node.find_mut(&format!("{TYPES}/Tile0")).unwrap().screen = Rect::new(10.0, 10.0, 100.0, 100.0);
        assert!(!col.frame(&mut node, &tmp, &towers, &mut sprites, &loc, Some(vec2(20.0, 20.0)), false));
        assert!(col.tower.is_none());
        col.tower = Some("DartMonkey".into());
        assert!(!col.frame(&mut node, &tmp, &towers, &mut sprites, &loc, None, false));
        assert!(!node.find("Canvas/TopTabs").unwrap().active);
        let sub = node.find(&format!("{SCREEN}/TopInfo/SubTitleBox")).unwrap();
        assert!(sub.active);
        assert_eq!(sub.rt.pos.y, SUBTITLE_Y);
        assert!(node.find(&format!("{SCREEN}/TopInfo/SubTitleBox/PageLeftBtn")).unwrap().active);
        assert!(node.find(&format!("{SCREEN}/TopInfo/SubTitleBox/PageRightBtn")).unwrap().active);
        assert!(node.find(&format!("{SCENE}/InstaCollection/InstaMonkeyEmpty")).unwrap().active);

        // PageRightBtn steps to the next tower (BoomerangMonkey) and triggers scroll reset.
        node.find_mut(&format!("{SCREEN}/TopInfo/SubTitleBox/PageRightBtn/Button")).unwrap().screen = Rect::new(300.0, 10.0, 40.0, 40.0);
        assert!(!col.frame(&mut node, &tmp, &towers, &mut sprites, &loc, Some(vec2(310.0, 20.0)), false));
        assert_eq!(col.tower.as_deref(), Some("BoomerangMonkey"));
        assert!(col.take_scroll_reset());

        // Toggle full_view -> populates all 64 valid combinations and clears InstaMonkeyEmpty.
        node.find_mut(&format!("{SCREEN}/CollectionViewToggle")).unwrap().screen = Rect::new(400.0, 100.0, 80.0, 80.0);
        assert!(!col.frame(&mut node, &tmp, &towers, &mut sprites, &loc, Some(vec2(420.0, 120.0)), false));
        assert!(col.take_scroll_reset());
        assert!(!node.find(&format!("{SCENE}/InstaCollection/InstaMonkeyEmpty")).unwrap().active);
        assert_eq!(node.find(ICONS).unwrap().children.len(), 64);
        for child in &node.find(ICONS).unwrap().children {
            if let Some(c) = child.find("CollectionNotify") { assert!(!c.active); }
            if let Some(n) = child.find("Notify") { assert!(!n.active); }
        }

        // Back button returns to tile grid cleanly without leaving the page.
        assert!(col.frame(&mut node, &tmp, &towers, &mut sprites, &loc, None, true));
        assert!(col.tower.is_none());
        assert!(col.take_scroll_reset());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

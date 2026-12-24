//! Where the HUD's own buttons are, for the controller (`crate::controller_field`): as last laid out.
use super::*;

impl Hud {
    fn tiles(&self) -> String { format!("{}/UITowers/Mask", if Self::layout().bottom { SHOP_BOTTOM } else { SHOP }) }

    /// The shop's tile under this point, unless a menu lies over it.
    pub fn tile_at(&self, p: Vec2, count: usize) -> Option<usize> {
        if self.powers.covers(p) || self.sandbox_blocks(p) { return None; }
        let list = self.tiles();
        (0..count).find(|i| self.shop.rect(&format!("{list}/Sorter/Tower{i}/Button")).is_some_and(|r| r.contains(p)))
    }

    /// All of the shop's tiles, also those scrolled out of sight; none while the shop isn't there.
    pub fn shop_tiles(&self, count: usize) -> Vec<crate::controller::Tile> {
        let list = self.tiles();
        if self.shop.rect(&list).is_none_or(|r| r.w <= 0.0) { return Vec::new(); }
        (0..count).map(|i| {
            let (rect, seen) = self.shop.find(&format!("{list}/Sorter/Tower{i}/Button")).map_or_else(Default::default, |n| (n.unclipped_screen, n.screen));
            crate::controller::Tile { rect, shows: seen.w * seen.h > 0.7 * rect.w * rect.h }
        }).collect()
    }

    /// The tile that's marked and whose name shows.
    pub fn marked_tile(&self) -> usize { self.shop_sel }
    pub fn mark_tile(&mut self, tile: usize) { self.shop_sel = tile; self.show_tile(Some(tile)); }

    /// Scrolls the shop until this tile is in view.
    pub fn show_tile(&mut self, tile: Option<usize>) {
        let (list, s) = (self.tiles(), Self::canvas_scale());
        let Some((view, at)) = self.shop.rect(&list).zip(tile.and_then(|i| self.shop.find(&format!("{list}/Sorter/Tower{i}")).map(|n| n.unclipped_screen))) else { return };
        let past = |low: f32, high: f32, from: f32, to: f32| if low < from { low - from } else { (high - to).max(0.0) };
        let by = if Self::layout().bottom { past(at.x, at.right(), view.x, view.right()) } else { past(at.y, at.bottom(), view.y, view.bottom()) };
        // (The shop keeps it inside the list's ends.)
        if by != 0.0 && at.w > 0.0 { (self.scroll, self.scroll_vel) = (self.scroll + by / s, 0.0); }
    }

    /// Why nothing happened, in the words a mouse click gets.
    pub fn refuse(&mut self, why: crate::controller::Refused) {
        let (key, text) = match why {
            crate::controller::Refused::Place => ("InvalidLocation", "Can't place tower there"),
            crate::controller::Refused::Cash => ("NotEnoughCash", "Not enough cash"),
        };
        let text = self.menus.loc.get(key).cloned().unwrap_or_else(|| text.into());
        self.helper.set(&text, 1.5);
    }

    /// The tower panel's Sell button.
    pub fn sell_button(&self) -> Option<Vec2> {
        self.tsm.rect("Ratio/Scaler/TowerElements/SelectedTowerWorth/Sell").filter(|r| self.tsm.active && r.w > 0.0).map(|r| r.center())
    }

    /// The selected tower's three upgrades (a hero has only the first) and the arrow that changes its targeting (its
    /// name, when there's only one).
    pub fn panel_buttons(&self, hero: bool) -> [Option<Vec2>; 4] {
        let at = |path: String| self.tsm.rect(&path).filter(|r| self.tsm.active && r.w > 0.0).map(|r| r.center());
        let row = |i: usize| if hero {
            (i == 0).then(|| ["Buttons/UnlockNextLevel", "NextUpgrade"].iter().find_map(|n| at(format!("{TSM_OPTS}/HeroDetails/{n}")))).flatten()
        } else {
            ["NextUpgrade", "ClosedPath"].iter().find_map(|n| at(format!("{TSM_OPTS}/TowerDetails/UpgradeObject_{}/{n}", i + 1)))
        };
        let theme = self.tsm.find(THEMES).and_then(|n| n.children.iter().find(|c| c.active)).map(|c| format!("{THEMES}/{}", c.name));
        let aim = theme.and_then(|t| ["TargetType/ForwardsButton", "BothHandsContainer/TSMTargetTypeRightHand/ForwardsButton", "TargetType"].iter().find_map(|n| at(format!("{t}/{n}"))));
        [row(0), row(1), row(2), aim]
    }

    /// The shop's Powers button, or the sandbox's bloon button in its place.
    pub fn powers_button(&self) -> Option<Vec2> {
        let shop = if Self::layout().bottom { SHOP_BOTTOM } else { SHOP };
        ["PowersButton", "ToggleBloons"].iter().find_map(|b| self.shop.rect(&format!("{shop}/{b}")).filter(|r| r.w > 0.0)).map(|r| r.center())
    }

    /// Something that scrolls lies under this point: the shop, Powers, the bloon menu.
    pub fn over_list(&self, p: Vec2) -> bool { Self::layout().shop.contains(p) || self.powers.covers(p) || self.sandbox_blocks(p) }

    /// Powers, Geraldo's shop or the bloon menu is open.
    pub fn menu_open(&self) -> bool { self.powers.open || self.geraldo.open || self.sandbox.open }

    /// The ability bar's icons, in its order; none while the bar is folded away. (Its own arrow is
    /// the first rect.)
    pub fn ability_buttons(&self) -> impl Iterator<Item = Vec2> { self.ability_rects.iter().skip(1).map(|r| r.center()) }
}

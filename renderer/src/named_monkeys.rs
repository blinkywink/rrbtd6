//! Named Monkeys (docs/dev/NAMED_MONKEYS.md; everything is owned here, so every player has them).
//!
//! TowerManager.CreateTower (VERIFIED-DISASM @0x180c27b54, Steam build) gives each tower a
//! `namedMonkeyKey` as it is made: a hero its skin's English name; any other tower that isn't a
//! sub-tower, Power or Geraldo item its base id followed by its owner's TowerInventory count of that
//! base id, this tower included (TowerInventory.CreatedTower / DestroyedTower: the towers there
//! are now). ProfileModel.ValidateNamedMonkeys names "<base id>1" for every base tower, so only a
//! tower placed while its owner has no other of its kind is a named monkey. Sub-towers, Powers
//! and Geraldo items have base ids of their own and never take a base tower's key, so counting
//! them too changes nothing.

use crate::ui::{Fonts, Sprites};
use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::{BTreeMap, HashMap};

const POPUP: &str = "AnimatedObject";
/// Popup.TransitionAnim.Scale: seconds the popup takes to scale in (as the sandbox's).
const POPUP_OPEN_SECS: f64 = 0.25;

/// The SetNamePopup being typed into (PopupScreen.ShowSetNamePopup): the key it names.
struct NameEdit {
    key: String,
    text: String,
    opened: f64,
}

/// A tower as track() sees it each frame.
pub struct Seen<'a> {
    pub id: u64,
    /// Its base id (TowerModel.baseId: the tower's id here).
    pub base: &'a str,
    /// Its owner's co-op slot (0 alone).
    pub owner: u8,
    /// A hero's English skin name.
    pub hero: Option<&'a str>,
    pub pops: u64,
    pub cash: f64,
    /// Upgrades bought: its tiers added up.
    pub tiers: u32,
}

/// A game's stats for one named monkey so far.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameStats {
    pub placed: u64,
    pub pops: u64,
    pub cash: f64,
    pub upgrades: u64,
}

impl GameStats {
    fn add(self, o: GameStats) -> GameStats {
        GameStats { placed: self.placed + o.placed, pops: self.pops + o.pops, cash: self.cash + o.cash, upgrades: self.upgrades + o.upgrades }
    }
}

#[derive(Default)]
pub struct NamedUi {
    /// Each live tower's key (tower id -> key), from when it was first seen.
    keys: HashMap<u64, String>,
    /// This player's named towers alive (tower id -> key, tiers when first seen, latest stats).
    live: HashMap<u64, (String, u32, GameStats)>,
    /// This game's stats of this player's named monkeys whose towers are gone, by key.
    gone: BTreeMap<String, GameStats>,
    /// SetNamePopup prefab.
    popup: Option<Node>,
    edit: Option<NameEdit>,
    /// The selected tower's owner when it's another co-op player's (set each frame by the caller).
    pub other_owner: Option<u8>,
    /// Other co-op players' names (slot -> key -> name), as they sent them.
    pub player_names: HashMap<u8, BTreeMap<String, String>>,
    /// The install root (the local profile).
    pub root: std::path::PathBuf,
}

impl NamedUi {
    pub fn load(root: &std::path::Path, prefabs: &std::path::Path) -> Self {
        Self { popup: Node::load(&prefabs.join("SetNamePopup.json")), root: root.to_owned(), ..Default::default() }
    }

    /// Keys for towers seen for the first time (in id order, the order they were made), and drops
    /// the gone ones first, as TowerInventory counts the towers there are when one is made.
    /// Player `me`'s named monkeys (a base tower's "<id>1", a hero) also keep this game's stats
    /// (AnalyticsTrackerSim.AddNamedMonkey: a named monkey placed starts its session stats).
    pub fn track(&mut self, towers: &[Seen], me: u8) {
        let ids: std::collections::HashSet<u64> = towers.iter().map(|t| t.id).collect();
        self.keys.retain(|id, _| ids.contains(id));
        for (id, (key, _, stats)) in self.live.iter() {
            if !ids.contains(id) {
                let g = self.gone.entry(key.clone()).or_default();
                *g = g.add(*stats);
            }
        }
        self.live.retain(|id, _| ids.contains(id));
        let mut new: Vec<&Seen> = towers.iter().filter(|t| !self.keys.contains_key(&t.id)).collect();
        new.sort_by_key(|t| t.id);
        for t in new {
            let key = match t.hero {
                Some(name) => name.to_owned(),
                None => {
                    // The towers of this base the owner has now: the ones keyed before, then this.
                    let count = towers.iter().filter(|o| o.base == t.base && o.owner == t.owner && o.hero.is_none() && (self.keys.contains_key(&o.id) || o.id == t.id)).count();
                    format!("{}{count}", t.base)
                }
            };
            if t.owner == me && (t.hero.is_some() || is_base_key(&key, t.base, false)) {
                self.live.insert(t.id, (key.clone(), t.tiers, GameStats { placed: 1, ..Default::default() }));
            }
            self.keys.insert(t.id, key);
        }
        for t in towers {
            if let Some((_, tiers0, stats)) = self.live.get_mut(&t.id) {
                *stats = GameStats { placed: 1, pops: t.pops, cash: t.cash, upgrades: t.tiers.saturating_sub(*tiers0) as u64 };
            }
        }
    }

    /// This game's stats so far for each of this player's named monkeys (the towers gone and the
    /// ones still there).
    pub fn game_stats(&self) -> BTreeMap<String, GameStats> {
        let mut out = self.gone.clone();
        for (key, _, s) in self.live.values() {
            let g = out.entry(key.clone()).or_default();
            *g = g.add(*s);
        }
        out
    }

    pub fn key(&self, tower: u64) -> Option<&str> {
        self.keys.get(&tower).map(String::as_str)
    }

    /// A new game: no keys or stats yet.
    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.keys.clear();
        self.live.clear();
        self.gone.clear();
        self.edit = None;
    }

    /// InGame.SetNamedMonkeyName: the popup for `key`, starting from its current name.
    pub fn edit(&mut self, key: &str, current: &str) {
        if self.popup.is_some() {
            self.edit = Some(NameEdit { key: key.to_owned(), text: current.to_owned(), opened: get_time() });
        }
    }

    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }

    /// The open SetNamePopup over everything: MonkeyNameHeader / MonkeyNameInstruction, the
    /// InputField (m_CharacterLimit 20), OK / Cancel. Returns (key, name) when confirmed
    /// (InGame.OnSetNamedMonkeyName; ProfileModel.SetMonkeyName ignores an empty name).
    pub fn draw_popup(&mut self, loc: &HashMap<String, String>, sprites: &mut Sprites, fonts: &Fonts, full: R, canvas_h: f32, s: f32) -> Option<(String, String)> {
        let edit = self.edit.as_mut()?;
        crate::controller::curtain();
        while let Some(c) = get_char_pressed() {
            if !c.is_control() && edit.text.chars().count() < crate::local_profile::MONKEY_NAME_MAX {
                edit.text.push(c);
            }
        }
        if crate::text_input::backspace_repeat() {
            edit.text.pop();
        }
        let caret = if (get_time() * 2.0) as i64 % 2 == 0 { "|" } else { "" };
        let field = format!("{}{caret}", edit.text);
        let opened = edit.opened;
        let text = |k: &str| loc.get(k).cloned().unwrap_or_else(|| k.to_string()).replace("\\n", "\n");
        let k = ((get_time() - opened) / POPUP_OPEN_SECS).clamp(0.0, 1.0) as f32;
        let n = self.popup.as_mut()?;
        n.set_text(&format!("{POPUP}/Banner/Title"), &text("MonkeyNameHeader"));
        n.set_text(&format!("{POPUP}/Description"), &text("MonkeyNameInstruction"));
        n.set_text(&format!("{POPUP}/Confirm/Text"), &text("OK"));
        n.set_text(&format!("{POPUP}/Cancel/Text"), &text("Cancel"));
        n.set_text(&format!("{POPUP}/InputField/Text Area/Text"), &field);
        // Scale in with a little overshoot (as the sandbox's SetValuePopup).
        let back = 1.70158;
        let e = 1.0 + (back + 1.0) * (k - 1.0).powi(3) + back * (k - 1.0).powi(2);
        if let Some(a) = n.find_mut(POPUP) {
            a.rt.scale = vec2(e, e);
        }
        let mut out = None;
        if k >= 1.0 {
            // Enter also confirms (DEVIATIONS.md: the game's InputField doesn't submit on Enter).
            if n.clicked(&format!("{POPUP}/Confirm")) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                let edit = self.edit.take()?;
                out = Some((edit.key, edit.text.trim().to_owned())).filter(|(_, name)| !name.is_empty());
            } else if n.clicked(&format!("{POPUP}/Cancel")) || is_key_pressed(KeyCode::Escape) {
                self.edit = None;
            }
        }
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        let mut ctx = Ctx { sprites, fonts, scale: s, canvas_h, clip: None };
        draw_tree(self.popup.as_mut()?, full, &mut ctx);
        out
    }
}

/// Whether `key` is a base tower's named monkey ("<base id>1" for a base tower id): the only keys
/// that can be renamed (heroes are keyed by their skin's name and keep it).
pub fn is_base_key(key: &str, base: &str, hero: bool) -> bool {
    !hero && key.strip_prefix(base) == Some("1")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen(id: u64, base: &'static str, owner: u8) -> Seen<'static> {
        Seen { id, base, owner, hero: None, pops: 0, cash: 0.0, tiers: 0 }
    }
    #[test]
    fn only_a_tower_placed_while_its_owner_has_none_of_its_kind_is_number_one() {
        let mut ui = NamedUi::default();
        ui.track(&[seen(1, "DartMonkey", 0)], 0);
        ui.track(&[seen(1, "DartMonkey", 0), seen(2, "DartMonkey", 0), seen(3, "DartMonkey", 1)], 0);
        assert_eq!((ui.key(1), ui.key(2), ui.key(3)), (Some("DartMonkey1"), Some("DartMonkey2"), Some("DartMonkey1")));
        // Sold: the count drops, so the next dart is the owner's 2nd again, not its 1st.
        ui.track(&[seen(2, "DartMonkey", 0), seen(4, "DartMonkey", 0)], 0);
        assert_eq!((ui.key(2), ui.key(4)), (Some("DartMonkey2"), Some("DartMonkey2")));
        // Both gone: the next is the 1st.
        ui.track(&[seen(5, "DartMonkey", 0)], 0);
        assert_eq!(ui.key(5), Some("DartMonkey1"));
        ui.track(&[seen(5, "DartMonkey", 0), Seen { hero: Some("Quincy"), ..seen(6, "Quincy", 0) }], 0);
        assert_eq!(ui.key(6), Some("Quincy"));
        assert!(is_base_key("DartMonkey1", "DartMonkey", false));
        assert!(!is_base_key("DartMonkey2", "DartMonkey", false));
        assert!(!is_base_key("Quincy", "Quincy", true));
    }
    #[test]
    fn a_named_monkeys_game_stats_add_up_its_towers() {
        let mut ui = NamedUi::default();
        ui.track(&[Seen { pops: 5, ..seen(1, "DartMonkey", 0) }, seen(2, "DartMonkey", 0)], 0);
        ui.track(&[Seen { pops: 40, cash: 3.0, tiers: 2, ..seen(1, "DartMonkey", 0) }, Seen { pops: 9, ..seen(2, "DartMonkey", 0) }], 0);
        // The first dart sold, then another dart: the 2nd of two, not a named monkey.
        ui.track(&[Seen { pops: 9, ..seen(2, "DartMonkey", 0) }], 0);
        ui.track(&[Seen { pops: 9, ..seen(2, "DartMonkey", 0) }, Seen { pops: 7, tiers: 1, ..seen(3, "DartMonkey", 0) }], 0);
        assert_eq!(ui.key(3), Some("DartMonkey2"));
        let stats = ui.game_stats();
        assert_eq!(stats["DartMonkey1"], GameStats { placed: 1, pops: 40, cash: 3.0, upgrades: 2 });
        assert_eq!(stats.len(), 1);
        // Another player's first dart isn't this player's named monkey.
        ui.track(&[seen(9, "BombShooter", 1)], 0);
        assert!(!ui.game_stats().contains_key("BombShooter1"));
    }
}

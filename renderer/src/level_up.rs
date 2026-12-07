//! Player rank ups: the game's LevelUpUI ("Level Up!" and the new rank), then each reward's own
//! screen (LevelUpMonkeyMoneyUI, LevelUpKnowledgeUnlockUI). InGame.DrainXpAndCheckLevelUp
//! (VERIFIED-DISASM @0x180a76fb0) checks at every round end and MainMenu.CheckRankUp on the home
//! screen: one Level Up per check, when Btd6Player.RankUpAvailable; LevelUpScreen.Open
//! (@0x1806bf400) ranks up once and gives the new rank's reward (local_profile::level_up), whose
//! screen is queued after it. In a game the screens pause it (InGame.Update stops the clock while
//! a menu is open). Tower / hero unlock rewards have no screen: everything is owned (DEVIATIONS.md).

use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Set when a round's XP reached the profile: the next frame checks for a rank up.
static CHECK: AtomicBool = AtomicBool::new(false);

/// InGame.DrainXpAndCheckLevelUp's check, after the XP is in the profile.
pub fn request_check() {
    CHECK.store(true, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    /// The rank shown and whether it's a veteran rank.
    Level(u32, bool),
    Money(u64),
    Knowledge,
    /// RewardsUI's Insta-Monkey! panel for a gift (index into `gifts`).
    Insta(usize),
}

/// One of the three scenes: its node (and the loaded copy, for the animator's write defaults),
/// runtime animators, and the controller's open / close clips.
struct Scene {
    node: Node,
    pristine: Node,
    runtime: serde_json::Value,
    controller: &'static str,
    open: &'static str,
    close: &'static str,
    screen: &'static str,
}

impl Scene {
    fn load(root: &Path, file: &str, controller: &'static str, open: &'static str, close: &'static str, screen: &'static str) -> Option<Self> {
        let node = crate::menus::scene(&root.join("ui/prefabs").join(format!("{file}.json")))?;
        let runtime = std::fs::read(root.join("ui/runtime").join(format!("{file}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Some(Self { pristine: node.clone(), node, runtime, controller, open, close, screen })
    }
    fn len(&self, clip: &str) -> f64 {
        crate::menus::end_clip_len(&self.runtime, self.controller, clip) as f64
    }
}

pub struct LevelUp {
    root: PathBuf,
    level: Option<Scene>,
    money: Option<Scene>,
    knowledge: Option<Scene>,
    /// RewardsUI (its InstaMonkeysScreen), the gifts shown, and the tower names.
    insta: Option<Scene>,
    gifts: Vec<crate::insta::Gift>,
    loc: std::collections::HashMap<String, String>,
    queue: VecDeque<Page>,
    /// The page showing, when it opened, and when its close began.
    current: Option<(Page, f64, Option<f64>)>,
    /// Checked on this visit to the home screen.
    home_checked: bool,
}

impl LevelUp {
    pub fn load(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            level: Scene::load(root, "LevelUpUI", "LevelUpAnimation", "Open", "Closed", "LevelUpCanvas/LevelUpScreen"),
            money: Scene::load(root, "LevelUpMonkeyMoneyUI", "RewardLoot", "RewardLootOpen", "RewardLootClosed", "LevelUpMonkeyMoneyCanvas/LevelUpMonkeyMoneyScreen"),
            knowledge: Scene::load(root, "LevelUpKnowledgeUnlockUI", "RewardLoot", "RewardLootOpen", "RewardLootClosed", "LevelUpKnowledgeUnlockCanvas/LevelUpKnowledgeUnlockScreen"),
            insta: Scene::load(root, "RewardsUI", "RewardLoot", "RewardLootOpen", "RewardLootClosed", "Canvas/RewardsScreens/InstaMonkeysScreen").map(|mut s| {
                // Only the Insta panel: the scene's other reward panels, its summary and buttons stay off.
                for p in ["SkipAllBtn", "SummaryScreen", "BtnNext", "TopInfo", "InstaMonkeysScreen/BannerXX", "InstaMonkeysScreen/Inventory"] {
                    s.node.set_active(&format!("Canvas/RewardsScreens/{p}"), false);
                }
                s.pristine = s.node.clone();
                s
            }),
            gifts: Vec::new(),
            loc: crate::menus::load_loc(&root.join("text").join("English.xml")),
            queue: VecDeque::new(),
            current: None,
            home_checked: false,
        }
    }

    /// MainMenu.CheckRankUp: once each time the home screen is shown (`on_home` while it is).
    pub fn home(&mut self, on_home: bool) {
        if !on_home {
            self.home_checked = self.is_open() && self.home_checked;
            return;
        }
        if !self.home_checked {
            self.home_checked = true;
            self.check(true);
        }
    }

    pub fn is_open(&self) -> bool {
        self.current.is_some()
    }

    /// A requested check (or `force`, the home screen's): opens the Level Up screen when a rank is
    /// owed, ranking up and queueing its reward's screen. Only with the local profile, off co-op
    /// spectating etc. (the caller decides). True when it opened.
    pub fn check(&mut self, force: bool) -> bool {
        // (A request waits while a screen is open.)
        if self.is_open() || !crate::frontend::account_preview::is_local() || std::env::var_os("RRBTD6_AUTOTEST").is_some() {
            return false;
        }
        let requested = CHECK.swap(false, Ordering::Relaxed);
        if !requested && !force {
            return false;
        }
        self.gifts.clear();
        // InGame.RoundEnd gifts its Insta Monkey (CheckAndGiftInsta) before the level up check.
        for g in crate::insta::take_pending() {
            self.gifts.push(g);
            self.queue.push_back(Page::Insta(self.gifts.len() - 1));
        }
        let ranks = crate::local_profile::ranks(&self.root);
        let mut shown = None;
        if self.level.is_some() && crate::local_profile::update(&self.root, |p| shown = crate::local_profile::level_up(p, ranks)).is_ok() {
            if let Some((rank, veteran, reward)) = shown {
                crate::frontend::account_preview::refresh_local(&self.root);
                self.queue.push_back(Page::Level(rank, veteran));
                match reward {
                    Some(crate::local_profile::Reward::MonkeyMoney(n)) => self.queue.push_back(Page::Money(n)),
                    Some(crate::local_profile::Reward::Knowledge) => self.queue.push_back(Page::Knowledge),
                    None => {}
                }
            }
        }
        if self.queue.is_empty() {
            return false;
        }
        self.next();
        self.is_open()
    }

    fn next(&mut self) {
        self.current = None;
        while let Some(page) = self.queue.pop_front() {
            if self.scene(page).is_some() {
                // LevelUpScreen.Open plays playerLevelUpSound (UIPlayerLevelUp).
                if matches!(page, Page::Level(..)) {
                    crate::audio::queue_ui("UIPlayerLevelUp");
                }
                self.current = Some((page, get_time(), None));
                return;
            }
        }
    }

    fn scene(&self, page: Page) -> Option<&Scene> {
        match page {
            Page::Level(..) => self.level.as_ref(),
            Page::Money(_) => self.money.as_ref(),
            Page::Knowledge => self.knowledge.as_ref(),
            Page::Insta(_) => self.insta.as_ref(),
        }
    }

    /// Draws the open screen over everything (input is the screen's); a click (or Enter, Space,
    /// Escape) once it has opened plays its close, then the next queued one opens.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) {
        let Some((page, opened, closing)) = self.current else { return };
        let now = get_time();
        let scene = match page {
            Page::Level(..) => self.level.as_mut(),
            Page::Money(_) => self.money.as_mut(),
            Page::Knowledge => self.knowledge.as_mut(),
            Page::Insta(_) => self.insta.as_mut(),
        };
        let Some(sc) = scene else { return };
        if let Some(c) = closing {
            if now - c >= sc.len(sc.close) {
                self.next();
                return;
            }
        }
        let screen = sc.screen;
        match page {
            Page::Level(rank, veteran) => {
                sc.node.set_text(&format!("{screen}/LevelUpHolder/LevelTxt"), &rank.to_string());
                // LevelUpScreen.veteranRankSprite: a veteran rank's holder is VeteranLvlHolder.
                sc.node.set_sprite(&format!("{screen}/LevelUpHolder"), Some(if veteran { "VeteranLvlHolder" } else { "LvlHolder" }));
            }
            Page::Money(n) => sc.node.set_text(&format!("{screen}/Item/Quantity"), &n.to_string()),
            Page::Knowledge => {}
            // InstaMonkeyRewardPanel.Bind (@0x18059ddd0): the tower's name, "a-b-c", the tiered
            // tower's portrait, NEW! when new to the collection. HYPOTHESIS P-INSTABG: the
            // container is InstaTier<n>Container by the top tier (at least 1).
            Page::Insta(i) => {
                if let Some(g) = self.gifts.get(i) {
                    let name = self.loc.get(&g.tower).cloned().unwrap_or_else(|| crate::spaced(&g.tower));
                    sc.node.set_text(&format!("{screen}/SubText/Text"), &name);
                    sc.node.set_text(&format!("{screen}/SubText/TierText"), &format!("{}-{}-{}", g.tiers[0], g.tiers[1], g.tiers[2]));
                    let key = format!("{}{}{}", g.tiers[0], g.tiers[1], g.tiers[2]);
                    let portrait = crate::menus::portrait_name(ctx.sprites, &g.tower, &key, None)
                        .or_else(|| crate::menus::portrait_name(ctx.sprites, &g.tower, "000", None));
                    sc.node.set_sprite(&format!("{screen}/Item/Icon"), portrait.as_deref());
                    sc.node.set_active(&format!("{screen}/Item/Icon"), portrait.is_some());
                    let top = (*g.tiers.iter().max().unwrap_or(&0)).max(1);
                    sc.node.set_sprite(&format!("{screen}/Item/BG"), Some(&format!("InstaTier{top}Container")));
                    sc.pristine.set_active(&format!("{screen}/Item/NewPip"), g.new);
                    sc.node.set_active(&format!("{screen}/Item/NewPip"), g.new);
                }
            }
        }
        crate::menus::reset_animated(&mut sc.node, &sc.pristine, &sc.runtime, sc.controller);
        let (clip, t) = match closing { Some(c) => (sc.close, now - c), None => (sc.open, now - opened) };
        crate::frontend::apply_animation(&mut sc.node, &sc.runtime, sc.controller, clip, Some(t as f32));
        crate::uitree::block_input(false);
        draw_tree(&mut sc.node, full, ctx);
        let opened_fully = closing.is_none() && now - opened >= sc.len(sc.open);
        let pressed = is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Escape);
        if opened_fully && pressed {
            if let Some(cur) = self.current.as_mut() {
                cur.2 = Some(now);
            }
        }
        crate::uitree::block_input(true);
    }
}

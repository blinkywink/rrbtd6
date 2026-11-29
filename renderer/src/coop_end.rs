//! The co-op victory screen (CoopVictoryUI: CoopVictoryScreen). It opens on every player's
//! stats with their callout (CoopStatsIn), and Next (CoopStatsOut) leads to the freeplay page
//! (CoopFreeplayIn): each player's panel and callout ribbon, the win's rewards, and Home / Review
//! Map / Freeplay. Freeplay waits ServerEvents.Coop.freeplayTimer (5 s) before it can be pressed,
//! and each player's confirm panel turns from loading to a tick once they press it. The match
//! enters freeplay when everyone has (coop_game.rs), and the screen goes with it.
//! research/coop_callouts_spec.md has the callout rules and CoopPlayerStatsPanel.Initialise.

use crate::callouts::{CoopSession, PARTICIPANT_AWARD};
use crate::game::Game;
use crate::hud::{money, Hud};
use crate::menus::MenuAction;
use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::Path;

const SCREEN: &str = "Canvas/CoopVictoryScreen";
const CONTROLLER: &str = "CoopVictoryAnimatorOverride";
/// ServerEvents.Coop.freeplayTimer (online/events.json): seconds before Freeplay can be pressed.
const FREEPLAY_TIMER: f64 = 5.0;

/// One player, as the screen shows them.
#[derive(Clone, Debug, Default)]
pub struct CoopEndPlayer {
    pub slot: u8,
    pub name: String,
    pub level: u32,
    pub medal: u8,
    pub medals: u32,
    pub hero_icon: Option<String>,
    pub banner: Option<String>,
    pub session: CoopSession,
    /// Their towers (ids) now.
    pub towers: Vec<u64>,
    pub away: bool,
    pub confirmed: bool,
}

/// What the main loop gives the screen each frame.
#[derive(Clone, Debug, Default)]
pub struct CoopEndView {
    pub me: u8,
    pub players: Vec<CoopEndPlayer>,
    /// The win's Monkey Money (the rewards' LootPanel).
    pub reward: u64,
}

pub struct CoopEndScreen {
    node: Option<Node>,
    pristine: Option<Node>,
    runtime: serde_json::Value,
    /// CalloutUiData by calloutId, the last of each (GetComponentsInChildren, last match wins).
    callout_ui: HashMap<u32, (String, String, Option<String>)>,
    /// The playing state (clip, since when, what its end does), the callouts picked when it
    /// opened, when the freeplay page came in, and whether Freeplay was pressed.
    state: (&'static str, f64, Option<MenuAction>),
    picks: Vec<(u8, u32, f64)>,
    freeplay_at: Option<f64>,
    pressed: bool,
}

impl CoopEndScreen {
    pub fn load(root: &Path, dir: &Path) -> Self {
        let path = dir.join("CoopVictoryUI.json");
        let mut node = crate::menus::scene(&path);
        if let Some(n) = node.as_mut() {
            // Neither golden bloons nor Monkey Teams are in this game (DEVIATIONS.md); the callout
            // data is only data.
            for p in ["CalloutData", "Container/FreeplayBackground/GoldenBloonContainer", "Container/FreeplayBackground/MonkeyTeamsContainer"] {
                n.set_active(&format!("{SCREEN}/{p}"), false);
            }
        }
        Self {
            pristine: node.clone(),
            node,
            runtime: std::fs::read_to_string(root.join("ui/runtime/CoopVictoryUI.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            callout_ui: crate::menus::callout_ui(&path, true),
            state: ("", 0.0, None),
            picks: Vec::new(),
            freeplay_at: None,
            pressed: false,
        }
    }
    pub fn available(&self) -> bool {
        self.node.is_some()
    }
    /// Opens on the stats (CoopVictoryScreen.Open), or on the freeplay page when back from Review Map.
    pub fn open(&mut self, reopen: bool) {
        self.state = (if reopen { "CoopFreeplayIn" } else { "CoopStatsIn" }, get_time(), None);
        if reopen { self.freeplay_at.get_or_insert(get_time()); } else { self.freeplay_at = None; self.pressed = false; self.picks.clear(); }
    }
}

/// N0, as LocalizationManager.FormatLong: thousands separated.
fn n0(v: f64) -> String {
    money(v.max(0.0).floor()).trim_start_matches('$').to_string()
}

impl Hud {
    pub(crate) fn draw_coop_victory(&mut self, game: &Game, full: R, canvas_h: f32, s: f32) -> Vec<MenuAction> {
        let mut out = Vec::new();
        let Some(view) = self.coop_end_view.clone() else { return out };
        let now = get_time();
        let sc = &mut self.menus.coop_end;
        if sc.state.0.is_empty() {
            sc.open(false);
        }
        // CalloutManager: built when the screen opens, from GameModel.randomSeed.
        if sc.picks.is_empty() {
            let sessions: Vec<(u8, CoopSession)> = view.players.iter().map(|p| (p.slot + 1, p.session)).collect();
            sc.picks = crate::callouts::coop_pick(&sessions, &game.difficulty, game.freeplay_seed);
        }
        let len = |clip: &str| crate::menus::end_clip_len(&sc.runtime, CONTROLLER, clip) as f64;
        let (clip, began, then) = sc.state;
        if clip == "CoopStatsOut" && now - began >= len(clip) {
            sc.state = ("CoopFreeplayIn", began + len(clip), None);
            sc.freeplay_at = Some(now);
        } else if clip == "CoopFreeplayOut" && now - began >= len(clip) {
            if let Some(a) = then {
                out.push(a);
                sc.state.2 = None;
            }
        }
        let (clip, began, _) = sc.state;
        let loc = &self.menus.loc;
        let text = |key: &str| loc.get(key).cloned().unwrap_or_else(|| key.to_string());
        let sprites = &mut self.sprites;
        let Some(n) = sc.node.as_mut() else { return out };
        if let Some(pristine) = &sc.pristine {
            crate::menus::reset_animated(n, pristine, &sc.runtime, CONTROLLER);
        }
        crate::frontend::apply_animation(n, &sc.runtime, CONTROLLER, clip, Some((now - began) as f32));
        crate::frontend::apply_animation(n, &sc.runtime, "CoopPlayerStats", "PlayerStatsIn", Some((now - began) as f32));
        let stats_page = matches!(clip, "CoopStatsIn" | "CoopStatsOut");
        let callout_of = |slot: u8| sc.picks.iter().find(|p| p.0 == slot + 1).map(|p| (p.1, p.2)).unwrap_or((PARTICIPANT_AWARD, 0.0));
        for i in 0..4u8 {
            let player = view.players.iter().find(|p| p.slot == i);
            // CoopPlayerStatsPanel.Initialise.
            let panel = format!("{SCREEN}/Container/StatsBackground/CoopPlayerStats/CoopPlayer_{}", i + 1);
            n.set_active(&panel, player.is_some());
            // CoopPlayerPanelFreeplay.Initialise and its ribbon and confirm panels.
            let info = format!("{SCREEN}/Container/FreeplayBackground/CoopPlayerInfo/CoopPlayer_{}/Player{}", i + 1, i + 1);
            let ribbon = format!("{SCREEN}/Container/FreeplayBackground/CoopPlayerRibbons/Ribbon_{}", i + 1);
            let confirm = format!("{SCREEN}/Container/FreeplayBackground/ConfirmInfo/ConfirmPlayer{}", i + 1);
            n.set_active(&info, player.is_some());
            let Some(p) = player else {
                n.set_active(&ribbon, false);
                n.set_active(&confirm, false);
                continue;
            };
            let (callout, value) = callout_of(i);
            let enabled = callout != PARTICIPANT_AWARD;
            let ui = sc.callout_ui.get(&callout).cloned();
            stats_panel(n, &panel, p, view.me, enabled, ui.as_ref(), value, game, sprites, &text);
            // The freeplay page's player panel: name, rank, their best co-op medal, hero, banner.
            n.set_text(&format!("{info}/Name"), &p.name);
            n.set_text(&format!("{info}/LvlStar/LvlTxt"), &p.level.to_string());
            n.set_sprite(&format!("{info}/LvlStar"), Some("LvlHolder"));
            const MEDALS: [&str; 6] = ["MedalCoopBronze", "MedalCoopSilver", "MedalCoopGold", "MedalCoopImpoppable", "MedalCoopImpoppableRuby", "MedalCoopImpoppableHematite"];
            n.set_sprite(&format!("{info}/Difficulty"), Some(MEDALS[(p.medal as usize).min(5)]));
            n.set_text(&format!("{info}/Difficulty/BestRound"), &p.medals.to_string());
            n.set_active(&format!("{info}/HeroIcon"), p.hero_icon.is_some());
            n.set_sprite(&format!("{info}/HeroIcon"), p.hero_icon.as_deref());
            n.set_active(&format!("{info}/CustomBanner"), p.banner.is_some());
            n.set_sprite(&format!("{info}/CustomBanner/Image"), p.banner.as_deref());
            n.set_active(&format!("{info}/PlayerDisconnected"), p.away);
            // No platform friends here (DEVIATIONS.md).
            n.set_active(&format!("{info}/FriendAdded"), false);
            n.set_active(&format!("{info}/InviteFriendBtn"), false);
            // CoopPlayerRibbonPanel: their callout, when they have one.
            n.set_active(&ribbon, enabled);
            if let Some((header, sub, sprite)) = ui.as_ref().filter(|_| enabled) {
                n.set_text(&format!("{ribbon}/MainInfoText"), &text(header));
                n.set_text(&format!("{ribbon}/SubInfoText"), &text(sub).replace("{0}", &(value as i32).to_string()));
                if let Some(sp) = sprite.as_deref().filter(|sp| sprites.has(sp)) {
                    n.set_sprite(&format!("{ribbon}/Icon"), Some(sp));
                }
            }
            // CoopConfirmFreeplayPanel: loading until they press Freeplay (PlayerConfirmedSandbox:
            // the tick), a cross once disconnected.
            n.set_active(&confirm, true);
            n.set_active(&format!("{confirm}/Disconnected"), p.away && !p.confirmed);
            n.set_active(&format!("{confirm}/Image"), !p.away || p.confirmed);
            if let Some(img) = n.find_mut(&format!("{confirm}/Image")) {
                img.spin_rate = if p.confirmed { 0.0 } else { -180.0 };
                if !p.confirmed { img.rt.rot = 0.0; }
                if let Some(i) = img.img.as_mut() {
                    i.sprite = Some(if p.confirmed { "TickGreenIcon" } else { "LoadingWheel" }.to_string());
                }
            }
        }
        // The rewards: the win's Monkey Money.
        if let (Some(template), Some(panel)) = (&self.menus.trophy_loot, n.find_mut(&format!("{SCREEN}/Container/FreeplayBackground/Rewards/LootPanel"))) {
            panel.children.retain(|c| c.name != "TrophyReward");
            if view.reward > 0 {
                let mut item = template.clone();
                item.set_text("Description", &format!("+{}", view.reward));
                panel.children.push(item);
            }
        }
        n.set_active(&format!("{SCREEN}/Container/FreeplayBackground/Rewards"), view.reward > 0);
        // Freeplay: pressable once the timer has filled (and not pressed already).
        let waited = sc.freeplay_at.map_or(0.0, |t| now - t);
        let ready = waited >= FREEPLAY_TIMER && !sc.pressed;
        let button = format!("{SCREEN}/Container/FreeplayBackground/Buttons/FreeplayButton");
        n.set_interactable(&button, ready);
        if let Some(i) = n.find_mut(&format!("{button}/Timer")).and_then(|t| t.img.as_mut()) {
            i.fill_amount = if waited < FREEPLAY_TIMER && !sc.pressed { (waited / FREEPLAY_TIMER) as f32 } else { 0.0 };
        }
        let mut state = sc.state;
        if stats_page {
            if clip == "CoopStatsIn" && n.clicked(&format!("{SCREEN}/Container/Buttons/NextButton")) {
                state = ("CoopStatsOut", now, None);
            }
        } else if clip == "CoopFreeplayIn" {
            if n.clicked(&format!("{SCREEN}/Container/FreeplayBackground/Buttons/HomeButton")) {
                out.push(MenuAction::Home);
            }
            if n.clicked(&format!("{SCREEN}/Container/FreeplayBackground/Buttons/ReviewMapBtn")) {
                state = ("CoopFreeplayOut", now, Some(MenuAction::ReviewMap));
            }
            if ready && n.clicked(&button) {
                sc.pressed = true;
                out.push(MenuAction::Freeplay);
            }
        }
        sc.state = state;
        let mut ctx = Ctx { sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        draw_tree(n, full, &mut ctx);
        out
    }
}

/// CoopPlayerStatsPanel.Initialise (both end screens): name, own-slot glow, the callout (its
/// header, text and icon) when there is one, the session's stats, the Monkey Star (their tower with
/// the most damage, the first of equals; its count in the pop panel) and Disconnected.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stats_panel(n: &mut Node, panel: &str, p: &CoopEndPlayer, me: u8, enabled: bool, ui: Option<&(String, String, Option<String>)>, value: f64,
    game: &Game, sprites: &mut crate::ui::Sprites, text: &dyn Fn(&str) -> String) {
    n.set_text(&format!("{panel}/PlayerName"), &p.name);
    n.set_active(&format!("{panel}/Glow"), p.slot == me);
    for part in ["FeaturedTowerDetail/Ribbon", "FeaturedTowerDetail/MainInfoText", "FeaturedTowerDetail/SubInfoText"] {
        n.set_active(&format!("{panel}/{part}"), enabled);
    }
    if let Some((header, sub, sprite)) = ui.filter(|_| enabled) {
        n.set_text(&format!("{panel}/FeaturedTowerDetail/MainInfoText"), &text(header));
        n.set_text(&format!("{panel}/FeaturedTowerDetail/SubInfoText"), &text(sub).replace("{0}", &(value as i32).to_string()));
        if let Some(sp) = sprite.as_deref().filter(|sp| sprites.has(sp)) {
            n.set_sprite(&format!("{panel}/TowerIcon"), Some(sp));
        }
    }
    let st = p.session.stats;
    for (row, v) in [("GameObject/TowersPlacedValue", st.towers_placed as f64), ("GameObject (1)/DamageValue", st.damage as f64),
        ("GameObject (2)/EcoValue", st.eco), ("GameObject (3)/MoabsValue", st.moabs() as f64), ("GameObject (4)/PowersValue", p.session.powers as f64),
        ("GameObject (5)/InstasValue", p.session.instas as f64), ("GameObject (6)/AbilitiesValue", st.abilities as f64),
        ("GameObject (7)/PopsValue", st.pops as f64), ("GameObject (8)/Value", st.cash_spent)] {
        n.set_text(&format!("{panel}/StatsDetail/Layout/{row}"), &n0(v));
    }
    // The Monkey Star: their tower with the most damage (the first of equals), its count
    // in the pop panel (the cash panel shows the same field, for cash towers).
    let star = game.towers.iter().filter(|t| t.sub.is_none() && p.towers.contains(&t.id)).fold(None::<&crate::game::Tower>, |best, t| {
        if best.is_none_or(|b| b.damage < t.damage) && t.damage > 0 { Some(t) } else { best }
    });
    for part in ["MonkeyStarDetail", "MonkeyStarDetail/PopInfo"] {
        n.set_active(&format!("{panel}/{part}"), star.is_some());
    }
    n.set_active(&format!("{panel}/MonkeyStarDetail/CashInfo"), false);
    if let Some(t) = star {
        n.set_text(&format!("{panel}/MonkeyStarDetail/PopInfo/PopCount"), &n0(t.damage as f64));
        let id = &game.tower_defs[t.def].0;
        let info_text = if game.hero_def(t.def).is_some() { text("Loot.InstaRank.Description").replace("{0}", &t.tiers[0].to_string()) }
            else if t.paragon.is_some() { "5-5-5".to_string() } else { format!("{}-{}-{}", t.tiers[0], t.tiers[1], t.tiers[2]) };
        n.set_text(&format!("{panel}/MonkeyStarDetail/InstaTower/TowerInfo"), &info_text);
        let top = (0..3).max_by_key(|&k| (t.tiers[k], 2 - k)).unwrap_or(0);
        let mut key = [b'0'; 3];
        key[top] = b'0' + t.tiers[top].min(5);
        let icon = crate::menus::portrait_name(sprites, id, std::str::from_utf8(&key).unwrap_or("000"), None);
        n.set_sprite(&format!("{panel}/MonkeyStarDetail/InstaTower/Icon"), icon.as_deref());
    }
    n.set_active(&format!("{panel}/PlayerDisconnected"), p.away && !enabled);
}

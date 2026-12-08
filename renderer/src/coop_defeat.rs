//! The co-op defeat screen (CoopDefeatUI: CoopDefeatScreen, VERIFIED-DECOMP Open @0x1808580e0,
//! Update @0x1808594c0). Title GetText("Defeat") (GetText("GameOverScreen") when lost in
//! freeplay), LivesCount "Game Over Round" with the round, the continue price ("Free" while the
//! profile's continuesUsed is 0), the bloons that leaked, and every player's stats panel with their
//! callout (as the victory screen: coop_end.rs). Home, Retry ("Restart?" popup: the match restarts
//! for everyone), Review Map and Continue (paid by the presser, the round replayed for everyone).
//! Retry and Continue start disabled, their Timer images filling over
//! ServerEvents.Coop.timerSettings.defeatScreenWait (5 s); then Retry turns on (its Timer stays
//! full) and Continue with canUseContinue (its Timer emptied; full without).
//! The CoopDefeat controller (its state machine, read from the AnimatorController): AnimationIndex 0
//! plays CoopCalloutsIn (CoopDefeatStatsIn), 3 (Next) CoopCalloutsOut (CoopDefeatStatsOut), which
//! leads on at its end to CoopSummaryIn (DefeatIn); 2 is CoopSummaryIn, 1 CoopSummaryOut (DefeatOut).
//! Open sets 2 unless the game was in freeplay (SummaryScreenData.isFreeplay), so a freeplay game
//! over opens on the stats; back from Review Map, DefeatIn. (DefeatInStats is no state's way in.)

use crate::callouts::{CoopSession, PARTICIPANT_AWARD};
use crate::coop_end::stats_panel;
use crate::game::Game;
use crate::hud::Hud;
use crate::menus::MenuAction;
use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::Path;

const SCREEN: &str = "Canvas/CoopDefeatPanel";
const CONTROLLER: &str = "CoopDefeat";
/// ServerEvents.Coop.timerSettings.defeatScreenWait (online/events.json, "00:00:05").
const DEFEAT_SCREEN_WAIT: f64 = 5.0;

pub struct CoopDefeatScreen {
    node: Option<Node>,
    pristine: Option<Node>,
    runtime: serde_json::Value,
    callout_ui: HashMap<u32, (String, String, Option<String>)>,
    /// The playing clip, since when, what its end does; the callouts; when it opened (the buttons'
    /// timers).
    state: (&'static str, f64, Option<MenuAction>),
    picks: Vec<(u8, u32, f64)>,
    opened: f64,
}

impl CoopDefeatScreen {
    pub fn load(root: &Path, dir: &Path) -> Self {
        let path = dir.join("CoopDefeatUI.json");
        let mut node = crate::menus::scene(&path);
        if let Some(n) = node.as_mut() {
            n.set_active(&format!("{SCREEN}/CalloutData"), false);
        }
        Self {
            pristine: node.clone(),
            node,
            runtime: std::fs::read_to_string(root.join("ui/runtime/CoopDefeatUI.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            callout_ui: crate::menus::callout_ui(&path, true),
            state: ("", 0.0, None),
            picks: Vec::new(),
            opened: 0.0,
        }
    }
    pub fn available(&self) -> bool {
        self.node.is_some()
    }
    /// CoopDefeatScreen.Open (or ReOpen, back from Review Map).
    pub fn open(&mut self, reopen: bool, freeplay: bool) {
        let clip = if !reopen && freeplay { "CoopDefeatStatsIn" } else { "DefeatIn" };
        self.state = (clip, get_time(), None);
        if !reopen {
            self.picks.clear();
            self.opened = get_time();
        }
    }
}

impl Hud {
    pub(crate) fn draw_coop_defeat(&mut self, game: &Game, full: R, canvas_h: f32, s: f32) -> Vec<MenuAction> {
        let mut out = Vec::new();
        let Some(view) = self.coop_end_view.clone() else { return out };
        let popup_open = self.menus.continue_popup.is_open();
        if popup_open {
            crate::uitree::block_input(true);
        }
        let now = get_time();
        let free = crate::local_profile::free_continue(&self.menus.root);
        let sc = &mut self.menus.coop_defeat;
        if sc.state.0.is_empty() {
            sc.open(false, game.freeplay);
        }
        if sc.picks.is_empty() {
            let sessions: Vec<(u8, CoopSession)> = view.players.iter().map(|p| (p.slot + 1, p.session)).collect();
            sc.picks = crate::callouts::coop_pick(&sessions, &game.difficulty, game.freeplay_seed);
        }
        let len = |clip: &str| crate::menus::end_clip_len(&sc.runtime, CONTROLLER, clip) as f64;
        let (clip, began, then) = sc.state;
        if clip == "CoopDefeatStatsOut" && now - began >= len(clip) {
            sc.state = ("DefeatIn", began + len(clip), None);
        } else if clip == "DefeatOut" && now - began >= len(clip) {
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
        let spin_len = crate::menus::end_clip_len(&sc.runtime, "DizzySpinAnimation", "spin").max(1e-3) as f64;
        crate::frontend::apply_animation(n, &sc.runtime, "DizzySpinAnimation", "spin", Some(((now - sc.opened).max(0.0) % spin_len) as f32));
        let callout_of = |slot: u8| sc.picks.iter().find(|p| p.0 == slot + 1).map(|p| (p.1, p.2)).unwrap_or((PARTICIPANT_AWARD, 0.0));
        for i in 0..4u8 {
            let player = view.players.iter().find(|p| p.slot == i);
            let panel = format!("{SCREEN}/StatsContainer/StatsBackground/CoopPlayerStats/CoopPlayer_{}", i + 1);
            n.set_active(&panel, player.is_some());
            let Some(p) = player else { continue };
            let (callout, value) = callout_of(i);
            let enabled = callout != PARTICIPANT_AWARD;
            let ui = sc.callout_ui.get(&callout).cloned();
            stats_panel(n, &panel, p, view.me, enabled, ui.as_ref(), value, game, sprites, &text);
        }
        n.set_text(&format!("{SCREEN}/TitleImage/TitleText"), &text(if game.freeplay { "GameOverScreen" } else { "Defeat" }));
        n.set_text(&format!("{SCREEN}/Container/LivesCount"), &text("Game Over Round").replace("{0}", &(game.round + 1).to_string()));
        let cost = if free { text("Free") } else { game.continue_cost().to_string() };
        n.set_text(&format!("{SCREEN}/Container/Buttons/ContinueButton/ContinueCost/CostValue"), &cost);
        // Bloons Leaked, as DefeatUI's.
        if let (Some(proto), Some(group)) = (self.menus.leak_entry.as_ref(), n.find_mut(&format!("{SCREEN}/Container/LivesLostBloons/BloonGroup"))) {
            group.children = game.cause_of_defeat().into_iter().map(|(id, dmg)| {
                let mut e = proto.clone();
                if let Some(img) = e.img.as_mut() {
                    img.sprite = game.bloon_sprite(&id.replace("Reanimated", "")).map(str::to_string);
                }
                e.set_active("LivesCount", dmg > 0.0 && dmg <= 50000.0);
                let v = if dmg.fract() == 0.0 { format!("{}", dmg as i64) } else { format!("{dmg}") };
                e.set_text("LivesCount", &format!("-{v}"));
                e
            }).collect();
        }
        // The buttons' wait (Update): both fill, then Retry on (Timer full), Continue with
        // canUseContinue (Timer empty; full without).
        let can_continue = game.continue_enabled();
        let waited = now - sc.opened;
        let ready = waited > DEFEAT_SCREEN_WAIT;
        let fill = if ready { None } else { Some((waited / DEFEAT_SCREEN_WAIT) as f32) };
        let retry = format!("{SCREEN}/Container/Buttons/RetryButton");
        let cont = format!("{SCREEN}/Container/Buttons/ContinueButton");
        n.set_active(&cont, can_continue);
        n.set_interactable(&retry, ready);
        n.set_interactable(&cont, ready && can_continue);
        for (b, done) in [(&retry, 1.0), (&cont, if can_continue { 0.0 } else { 1.0 })] {
            if let Some(i) = n.find_mut(&format!("{b}/Timer")).and_then(|t| t.img.as_mut()) {
                i.fill_amount = fill.unwrap_or(done);
            }
        }
        let mut state = sc.state;
        let mut ask = None;
        if clip == "CoopDefeatStatsIn" {
            if n.clicked(&format!("{SCREEN}/StatsContainer/NextButton/NextButton")) {
                state = ("CoopDefeatStatsOut", now, None);
            }
        } else if clip == "DefeatIn" {
            if n.clicked(&format!("{SCREEN}/Container/Buttons/HomeButton")) {
                out.push(MenuAction::Home);
            }
            if n.clicked(&format!("{SCREEN}/Container/Buttons/ReviewMapBtn")) {
                state = ("DefeatOut", now, Some(MenuAction::ReviewMap));
            }
            if ready && n.clicked(&retry) {
                ask = Some(true);
            }
            if ready && can_continue && n.clicked(&cont) {
                ask = Some(false);
            }
        }
        sc.state = state;
        let panel = n.common_panel().map(|p| p.money) == Some(true);
        let mut ctx = Ctx { sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        draw_tree(n, full, &mut ctx);
        self.end_overlays(panel, game, full, canvas_h, s, ask, popup_open, &mut out);
        out
    }
}

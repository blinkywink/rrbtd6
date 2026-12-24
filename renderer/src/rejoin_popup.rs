//! Rejoining the last co-op match after closing the game (MainMenu.CheckAndRejoinCoopGame): once a
//! run, on the home screen, after the host confirms a saved seat, the CommonPopup asks
//! LostConnectionRejoin ("Connection lost. Rejoin your co-op game?") with Rejoin / No. No keeps the
//! ticket: the Co-op screen's Rejoin Co-op button still offers the match (not in the game, where
//! a No can't be taken back; DEVIATIONS.md).

use crate::uitree::{block_input, draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::Path;

const LAYOUT: &str = "AnimatedObject/Layout";
/// Popup.TransitionAnim.Scale: seconds the popup takes to scale in (as the support popup).
const OPEN_SECS: f64 = 0.25;

pub struct RejoinPopup {
    node: Option<Node>,
    opened_at: Option<f64>,
    /// Asked (or nothing to ask) already this run.
    decided: bool,
}

/// The answer, on the frame the popup closes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RejoinChoice {
    Rejoin,
    No,
}

impl RejoinPopup {
    pub fn load(prefabs: &Path, loc: &HashMap<String, String>) -> Self {
        let text = |k: &str, d: &str| loc.get(k).cloned().unwrap_or_else(|| d.to_owned());
        let node = Node::load(&prefabs.join("CommonPopup.json")).map(|mut n| {
            for p in ["Buttons/ConfirmButton/CashInfo", "CashInfo", "UserId", "GameVersion", "Cross", "Tick", "Spinner"] {
                n.set_active(&format!("{LAYOUT}/{p}"), false);
            }
            n.hide_named(&["Jewel"]);
            n.set_text(&format!("{LAYOUT}/Banner/Title"), &text("Rejoin Coop", "Rejoin Co-op"));
            n.set_text(&format!("{LAYOUT}/Body"), &text("LostConnectionRejoin", "Connection lost. Rejoin your co-op game?"));
            n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), &text("Rejoin", "Rejoin"));
            n.set_text(&format!("{LAYOUT}/Buttons/CancelButton/CancelText"), &text("No", "No"));
            n
        });
        Self { node, opened_at: None, decided: false }
    }

    /// On the home screen: asks once a run when the last co-op match can be rejoined.
    pub fn update_offer(&mut self, available:bool, home:bool) {
        if !available || !home {
            self.opened_at=None;
            return;
        }
        if self.decided {
            return;
        }
        self.decided = true;
        if std::env::var_os("RRBTD6_AUTOTEST").is_none() {
            self.opened_at = Some(get_time());
        }
    }

    /// Opens it now with other words (a room link while playing: links.rs).
    pub fn ask(&mut self, title: &str, body: &str, confirm: &str, cancel: &str) {
        if let Some(n) = self.node.as_mut() {
            n.set_text(&format!("{LAYOUT}/Banner/Title"), title);
            n.set_text(&format!("{LAYOUT}/Body"), body);
            n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), confirm);
            n.set_text(&format!("{LAYOUT}/Buttons/CancelButton/CancelText"), cancel);
            n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), true);
        }
        self.decided = true;
        self.opened_at = Some(get_time());
    }

    /// Opens it with one button (`ok`; Enter or Escape answer it too).
    pub fn ask_ok(&mut self, title: &str, body: &str, ok: &str) {
        self.ask(title, body, ok, "");
        if let Some(n) = self.node.as_mut() {
            n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), false);
        }
    }

    pub fn is_open(&self) -> bool {
        self.opened_at.is_some() && self.node.is_some()
    }

    /// Draws the popup over the dimmed screen; the answer on the frame it closes.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> Option<RejoinChoice> {
        let opened = self.opened_at?;
        let n = self.node.as_mut()?;
        let k = ((get_time() - opened) / OPEN_SECS).clamp(0.0, 1.0) as f32;
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        // Scale in with a little overshoot.
        let back = 1.70158;
        let e = 1.0 + (back + 1.0) * (k - 1.0).powi(3) + back * (k - 1.0).powi(2);
        if let Some(a) = n.find_mut("AnimatedObject") {
            a.rt.scale = vec2(e, e);
        }
        block_input(false);
        crate::controller::curtain();
        draw_tree(n, full, ctx);
        let choice = if k < 1.0 {
            None
        } else if n.clicked(&format!("{LAYOUT}/Buttons/ConfirmButton")) || is_key_pressed(KeyCode::Enter) {
            Some(RejoinChoice::Rejoin)
        } else if n.clicked(&format!("{LAYOUT}/Buttons/CancelButton")) || is_key_pressed(KeyCode::Escape) {
            Some(RejoinChoice::No)
        } else {
            None
        };
        if choice.is_some() {
            self.opened_at = None;
        }
        block_input(choice.is_none());
        choice
    }
}

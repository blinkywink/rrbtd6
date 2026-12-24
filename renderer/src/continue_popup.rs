//! The end screens' Continue and Restart popups, on the CommonPopup.
//! Continue (DefeatScreen.ContinueClick @0x180859fe0, CoopDefeatScreen.ShowContinuePopup
//! @0x180858cf0, VERIFIED-DECOMP): PopupScreen.ShowPaymentPopup("Continue?", "Continue Details"
//! (or "FirstTimeContinue" while the profile's continuesUsed is 0), continuePrice, "Continue",
//! "Cancel"), its confirm button showing the price and the top the Monkey Money; with less Monkey
//! Money than the price, ShowPopup("btd6_monkeymoney", "btd6_needmoremonkeymoneyprompt_no_iap",
//! "OK") instead (the store is left out, DEVIATIONS.md 1).
//! Restart (CoopDefeatScreen.ShowRestartPopup @0x180859290): ShowPopup("Restart?", "Restart
//! Details", "Restart", "Cancel").

use crate::uitree::{block_input, draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::Path;

const LAYOUT: &str = "AnimatedObject/Layout";
/// Popup.TransitionAnim.Scale: seconds the popup takes to scale in.
const OPEN_SECS: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Pay,
    NotEnough,
    Restart,
}

/// What was confirmed, on the frame the popup closes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Continue,
    Restart,
    /// Cancelled, or the not-enough popup's OK.
    Closed,
}

pub struct ContinuePopup {
    node: Option<Node>,
    loc: HashMap<String, String>,
    open: Option<(Kind, f64)>,
}

impl ContinuePopup {
    pub fn load(prefabs: &Path, loc: &HashMap<String, String>) -> Self {
        let node = Node::load(&prefabs.join("CommonPopup.json")).map(|mut n| {
            for p in ["CashInfo/MoreBtn", "CashInfo/DEBUGBtn", "CashInfo/DEBUGInputField", "UserId", "GameVersion", "Cross", "Tick", "Spinner"] {
                n.set_active(&format!("{LAYOUT}/{p}"), false);
            }
            n.hide_named(&["Jewel"]);
            n
        });
        Self { node, loc: loc.clone(), open: None }
    }

    fn text(&self, k: &str, d: &str) -> String {
        self.loc.get(k).cloned().unwrap_or_else(|| d.to_owned())
    }

    fn set(&mut self, kind: Kind, title: &str, body: &str, ok: &str, cancel: Option<&str>, price: Option<u32>, money: Option<u64>) {
        let Some(n) = self.node.as_mut() else { return };
        n.set_text(&format!("{LAYOUT}/Banner/Title"), title);
        n.set_text(&format!("{LAYOUT}/Body"), body);
        n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), ok);
        n.set_text(&format!("{LAYOUT}/Buttons/CancelButton/CancelText"), cancel.unwrap_or(""));
        n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), cancel.is_some());
        n.set_active(&format!("{LAYOUT}/Buttons/ConfirmButton/CashInfo"), price.is_some());
        n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/CashInfo/CashText"), &price.unwrap_or(0).to_string());
        n.set_active(&format!("{LAYOUT}/CashInfo"), money.is_some());
        n.set_text(&format!("{LAYOUT}/CashInfo/CashInfo/Text"), crate::hud::money(money.unwrap_or(0) as f64).trim_start_matches('$'));
        self.open = Some((kind, get_time()));
    }

    /// Continue pressed: the payment popup (price 0 for the free first one), or the not-enough one.
    pub fn open(&mut self, price: u32, free: bool, money: u64) {
        if free || money >= price as u64 {
            let body = if free { self.text("FirstTimeContinue", "") } else { self.text("Continue Details", "") };
            let (title, ok, cancel) = (self.text("Continue?", "Continue?"), self.text("Continue", "Continue"), self.text("Cancel", "Cancel"));
            self.set(Kind::Pay, &title, &body, &ok, Some(&cancel), Some(if free { 0 } else { price }), Some(money));
        } else {
            let (title, body, ok) = (self.text("btd6_monkeymoney", "Monkey Money"), self.text("btd6_needmoremonkeymoneyprompt_no_iap", "Not enough Monkey Money!"), self.text("OK", "OK"));
            self.set(Kind::NotEnough, &title, &body, &ok, None, None, Some(money));
        }
    }

    /// Restart pressed (co-op defeat).
    pub fn restart(&mut self) {
        let (title, body, ok, cancel) = (self.text("Restart?", "Restart?"), self.text("Restart Details", ""), self.text("Restart", "Restart"), self.text("Cancel", "Cancel"));
        self.set(Kind::Restart, &title, &body, &ok, Some(&cancel), None, None);
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some() && self.node.is_some()
    }

    /// Draws it over the dimmed screen; the answer on the frame it closes.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> Option<Answer> {
        let (kind, opened) = self.open?;
        let n = self.node.as_mut()?;
        let k = ((get_time() - opened) / OPEN_SECS).clamp(0.0, 1.0) as f32;
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        let back = 1.70158;
        let e = 1.0 + (back + 1.0) * (k - 1.0).powi(3) + back * (k - 1.0).powi(2);
        if let Some(a) = n.find_mut("AnimatedObject") {
            a.rt.scale = vec2(e, e);
        }
        block_input(false);
        crate::controller::curtain();
        draw_tree(n, full, ctx);
        let confirm = match kind {
            Kind::Pay => Answer::Continue,
            Kind::Restart => Answer::Restart,
            Kind::NotEnough => Answer::Closed,
        };
        let answer = if k < 1.0 {
            None
        } else if n.clicked(&format!("{LAYOUT}/Buttons/ConfirmButton")) || is_key_pressed(KeyCode::Enter) {
            Some(confirm)
        } else if kind != Kind::NotEnough && (n.clicked(&format!("{LAYOUT}/Buttons/CancelButton")) || is_key_pressed(KeyCode::Escape)) {
            Some(Answer::Closed)
        } else {
            None
        };
        if answer.is_some() {
            self.open = None;
        }
        block_input(answer.is_none());
        answer
    }
}

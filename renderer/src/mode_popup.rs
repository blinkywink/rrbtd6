//! The popups some modes open as a match starts (InGame.StartMatch -> CheckGameType @0x180a73270):
//! - CHIMPS ("Clicks"), Half Cash, Impoppable and Deflation: InGame.ShowEventPopup(key, image, true,
//!   delay 0.5) shows PopupScreen.eventPopupPR (FirstTimePanel) every time (showEvenIfSeen),
//!   0.5 s in, with GetText(key + "title"), GetText(key + "description") (Deflation:
//!   ShowPopupForCoopDeflation formats it with the round, GetCurrentRound() + 1, and the cash),
//!   PopupScreen.popupImagesSR[image] (21 ClicksBtn, 26 HalfMoneyBtn, 20 ImpoppableBtn,
//!   22 DeflationBtn) and one "OK" button (no cancel). The game clock pauses meanwhile.
//! - Apopalypse: StartMatchApop (@0x180a8a920) disables hotkeys and PopupScreen.
//!   ShowApopalypseWarningPopup opens ApopalypsePanel at once (et_apopalypsetitle / description,
//!   popupImagesSR[23] ApopalypseBtn); its Play button's callback (<StartMatchApop>b__281_0)
//!   is UnityToSimulation.StartRound: the rounds start, and run on without breaks.
//! Both open with the Popup's FirstTimeScaleIn state and close with FirstTimeScaleOut.

use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

/// InGame.ShowEventPopup's delay before the popup shows (CheckGameType: 0.5).
const EVENT_DELAY: f64 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// FirstTimePanel: the localization key and the popupImagesSR sprite.
    Event { key: &'static str, image: &'static str, body: Option<String> },
    Apopalypse,
}

/// What the popup gives back on the frame its button is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Ok,
    /// Apopalypse's Play: start the rounds (UnityToSimulation.StartRound).
    StartRounds,
}

struct Open {
    kind: Kind,
    /// The first frame it was drawn (get_time), from which the delay and scale-in run.
    opened: Option<f64>,
    closing: Option<f64>,
}

pub struct ModePopup {
    event: Option<Node>,
    apop: Option<Node>,
    event_rt: Value,
    apop_rt: Value,
    loc: HashMap<String, String>,
    open: Option<Open>,
}

/// The mode's popup (CheckGameType), from game.json's mode name (frontend MODE_BUTTONS).
pub fn kind_for(mode_name: &str) -> Option<Kind> {
    let mode = mode_name.rsplit(' ').next().unwrap_or(mode_name);
    match mode {
        "CHIMPS" | "Clicks" => Some(Kind::Event { key: "et_clicks", image: "ClicksBtn", body: None }),
        "Deflation" => Some(Kind::Event { key: "et_deflation", image: "DeflationBtn", body: None }),
        "Apopalypse" => Some(Kind::Apopalypse),
        "HalfCash" => Some(Kind::Event { key: "et_halfcash", image: "HalfMoneyBtn", body: None }),
        "Impoppable" => Some(Kind::Event { key: "et_impoppable", image: "ImpoppableBtn", body: None }),
        _ => None,
    }
}

fn runtime(prefabs: &Path, name: &str) -> Value {
    let mut all: Value = std::fs::read_to_string(prefabs.join(format!("../runtime/{name}.json"))).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    // The clips name paths from the prefab root.
    let prefix = format!("{name}/");
    for animator in all["animators"].as_array_mut().into_iter().flatten() {
        for clip in animator["clips"].as_array_mut().into_iter().flatten() {
            for binding in clip["bindings"].as_array_mut().into_iter().flatten() {
                if let Some(p) = binding["path"].as_str().and_then(|p| p.strip_prefix(&prefix)) {
                    binding["path"] = p.to_owned().into();
                }
            }
        }
    }
    all
}

fn clip_len(rt: &Value, clip: &str) -> f32 {
    rt["animators"].as_array().into_iter().flatten().flat_map(|a| a["clips"].as_array().into_iter().flatten())
        .find(|c| c["name"].as_str() == Some(clip))
        .map(|c| (c["stop"].as_f64().unwrap_or(0.0) - c["start"].as_f64().unwrap_or(0.0)) as f32).unwrap_or(0.0)
}

impl ModePopup {
    pub fn load(prefabs: &Path, loc: &HashMap<String, String>) -> Self {
        let event = Node::load(&prefabs.join("FirstTimePanel.json")).map(|mut n| {
            // SetCancelButton(null): only OK; no gamepad jewels.
            n.set_active("AnimatedObject/Buttons/CancelButton", false);
            n.hide_named(&["Jewel"]);
            n
        });
        let apop = Node::load(&prefabs.join("ApopalypsePanel.json")).map(|mut n| {
            n.hide_named(&["Jewel"]);
            n
        });
        Self { event, apop, event_rt: runtime(prefabs, "FirstTimePanel"), apop_rt: runtime(prefabs, "ApopalypsePanel"), loc: loc.clone(), open: None }
    }

    fn text(&self, key: &str) -> String {
        self.loc.get(key).cloned().unwrap_or_default().replace("\\n", "\n")
    }

    /// CheckGameType for a match starting: `round` is the round it starts on (0-based) and
    /// `cash` the starting cash (Deflation's text).
    pub fn start(&mut self, mode_name: &str, sandbox: bool, round: usize, cash: f64) {
        self.open = None;
        // (Autotests see it only when asked: RRBTD6_MODE_POPUP=1.)
        let autotest = std::env::var_os("RRBTD6_AUTOTEST").is_some() && std::env::var_os("RRBTD6_MODE_POPUP").is_none();
        if sandbox || autotest {
            return;
        }
        let Some(mut kind) = kind_for(mode_name) else { return };
        if let Kind::Event { key: "et_deflation", body, .. } = &mut kind {
            // LocalizationManager.Format(et_deflationdescription, [round + 1, (int)cash]).
            *body = Some(self.text("et_deflationdescription").replace("{0}", &(round + 1).to_string()).replace("{1}", &(cash as i64).to_string()));
        }
        let (title, body) = match &kind {
            Kind::Event { key, body, .. } => (self.text(&format!("{key}title")), body.clone().unwrap_or_else(|| self.text(&format!("{key}description")))),
            Kind::Apopalypse => (self.text("et_apopalypsetitle"), self.text("et_apopalypsedescription")),
        };
        let ok = self.text("OK");
        let (node, rt, prefix, icon) = match &kind {
            Kind::Event { image, .. } => (self.event.as_mut(), &self.event_rt, "AnimatedObject", *image),
            Kind::Apopalypse => (self.apop.as_mut(), &self.apop_rt, "AnimatedObject", "ApopalypseBtn"),
        };
        let Some(n) = node else { return };
        n.set_text(&format!("{prefix}/Banner/Title"), &title);
        n.set_text(&format!("{prefix}/Body"), &body);
        n.set_text(&format!("{prefix}/Buttons/OKButton/Text"), &ok);
        n.set_sprite(&format!("{prefix}/IconContainer/Icon"), Some(icon));
        let clip = if kind == Kind::Apopalypse { "ApopalypseScaleIn" } else { "FirstTimeScaleIn" };
        crate::frontend::apply_animation(n, rt, if kind == Kind::Apopalypse { "ApopalypsePopUpAnim" } else { "FirstTimePopUpAnim" }, clip, Some(0.0));
        self.open = Some(Open { kind, opened: None, closing: None });
    }

    /// Up (or about to show): the game takes no input meanwhile.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Draws the popup over the HUD; the answer on the frame its button is pressed.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> Option<Answer> {
        let now = get_time();
        let open = self.open.as_mut()?;
        let apop = open.kind == Kind::Apopalypse;
        let delay = if apop { 0.0 } else { EVENT_DELAY };
        let opened = *open.opened.get_or_insert(now);
        let t = (now - opened - delay) as f32;
        if t < 0.0 {
            return None;
        }
        let (node, rt, controller, scale_in, scale_out, reverse_out) = if apop {
            (self.apop.as_mut(), &self.apop_rt, "ApopalypsePopUpAnim", "ApopalypseScaleIn", "ApopalypseScaleOut", false)
        } else {
            // FirstTimeScaleOut is FirstTimeScaleIn at speed -1.
            (self.event.as_mut(), &self.event_rt, "FirstTimePopUpAnim", "FirstTimeScaleIn", "FirstTimeScaleIn", true)
        };
        let Some(n) = node else {
            self.open = None;
            return None;
        };
        let mut answer = None;
        match open.closing {
            Some(at) => {
                let e = (now - at) as f32;
                let len = clip_len(rt, scale_out);
                if e >= len {
                    self.open = None;
                    return None;
                }
                crate::frontend::apply_animation(n, rt, controller, scale_out, Some(if reverse_out { len - e } else { e }));
            }
            None => {
                crate::frontend::apply_animation(n, rt, controller, scale_in, Some(t));
                if apop {
                    // The warning's sparks loop on their own layer.
                    let len = clip_len(rt, "ApopalypseSparks").max(1e-3);
                    crate::frontend::apply_animation(n, rt, controller, "ApopalypseSparks", Some(t % len));
                }
            }
        }
        if !apop && open.closing.is_none() {
            // PopupScreen.CreateBackground: the screen dims behind an event popup.
            let k = (t / 0.25).clamp(0.0, 1.0);
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        }
        crate::uitree::block_input(false);
        draw_tree(n, full, ctx);
        if open.closing.is_none() {
            let pressed = if apop { n.clicked("AnimatedObject/PlayButton") } else { n.clicked("AnimatedObject/Buttons/OKButton") };
            if pressed {
                open.closing = Some(now);
                answer = Some(if apop { Answer::StartRounds } else { Answer::Ok });
            }
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_with_a_start_popup() {
        assert!(matches!(kind_for("CHIMPS"), Some(Kind::Event { key: "et_clicks", image: "ClicksBtn", .. })));
        assert!(matches!(kind_for("Hard HalfCash"), Some(Kind::Event { key: "et_halfcash", image: "HalfMoneyBtn", .. })));
        assert!(matches!(kind_for("Impoppable"), Some(Kind::Event { key: "et_impoppable", .. })));
        assert!(matches!(kind_for("Easy Deflation"), Some(Kind::Event { key: "et_deflation", image: "DeflationBtn", .. })));
        assert_eq!(kind_for("Medium Apopalypse"), Some(Kind::Apopalypse));
        for none in ["Easy", "Medium", "Hard", "Medium Reverse", "Hard AlternateBloonsRounds", "Easy Sandbox", "Hard DoubleMoabHealth"] {
            assert_eq!(kind_for(none), None, "{none}");
        }
    }

    /// The local export (skipped without one): Deflation's text has its round and cash.
    #[test]
    fn deflation_text_is_formatted() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("ui/prefabs/FirstTimePanel.json").exists() {
            return;
        }
        let loc = HashMap::from([("et_deflationdescription".to_owned(), "Start at round {0} with {1} cash, but you can't earn any more.".to_owned()),
            ("et_deflationtitle".to_owned(), "Deflation".to_owned())]);
        let mut p = ModePopup::load(&root.join("ui/prefabs"), &loc);
        p.start("Easy Deflation", false, 30, 20000.0);
        assert!(p.is_open());
        let n = p.event.as_ref().unwrap();
        assert_eq!(n.find("AnimatedObject/Body").unwrap().txt.as_ref().unwrap().text, "Start at round 31 with 20000 cash, but you can't earn any more.");
        p.start("Easy Sandbox", true, 0, 0.0);
        assert!(!p.is_open());
    }
}

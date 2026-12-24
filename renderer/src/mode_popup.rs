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

/// InGame.ShowEventPopup's delay before the popup shows (CheckGameType: 0.5;
/// UiCoopManager.ShowYourAreaOnLoadPopup: 1.0).
const EVENT_DELAY: f64 = 0.5;
const COOP_DELAY: f64 = 1.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// FirstTimePanel: the localization key and the popupImagesSR sprite.
    Event { key: &'static str, image: &'static str, body: Option<String> },
    /// UiCoopManager.ShowYourAreaOnLoadPopup: FirstTimePanel with CoOpIcon & CoopTriggerText.
    Coop { title: String, body: String },
    Apopalypse,
}

/// What the popup gives back on the frame its button is pressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Answer {
    Ok,
    /// Co-op start popup's OK: trigger PlaceTowerHere green area highlight when split.
    CoopOk,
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
    queue: std::collections::VecDeque<Kind>,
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
        Self { event, apop, event_rt: runtime(prefabs, "FirstTimePanel"), apop_rt: runtime(prefabs, "ApopalypsePanel"), loc: loc.clone(), open: None, queue: Default::default() }
    }

    fn text(&self, key: &str) -> String {
        self.loc.get(key).cloned().unwrap_or_default().replace("\\n", "\n")
    }

    fn show_in_autotest() -> bool {
        !(std::env::var_os("RRBTD6_AUTOTEST").is_some() && std::env::var_os("RRBTD6_MODE_POPUP").is_none())
    }

    /// CheckGameType for a match starting: `round` is the round it starts on (0-based) and
    /// `cash` the starting cash (Deflation's text).
    pub fn start(&mut self, mode_name: &str, sandbox: bool, round: usize, cash: f64) {
        self.open = None;
        self.queue.clear();
        if sandbox || !Self::show_in_autotest() {
            return;
        }
        let Some(mut kind) = kind_for(mode_name) else { return };
        if let Kind::Event { key: "et_deflation", body, .. } = &mut kind {
            // LocalizationManager.Format(et_deflationdescription, [round + 1, (int)cash]).
            *body = Some(self.text("et_deflationdescription").replace("{0}", &(round + 1).to_string()).replace("{1}", &(cash as i64).to_string()));
        }
        self.enqueue(kind);
    }

    /// UiCoopManager.ShowYourAreaOnLoadPopup (@0x180dab3f0 in 58.2): shares cash/XP rule and
    /// `{difficulty} - {mode}`; queued behind any active mode popup (like CHIMPS).
    pub fn start_coop(&mut self, difficulty: &str, mode_name: &str) {
        if !Self::show_in_autotest() {
            return;
        }
        let diff_label = self.loc.get(difficulty).cloned().unwrap_or_else(|| difficulty.to_owned());
        let suffix = mode_name.rsplit(' ').next().unwrap_or(mode_name);
        let selected_mode = match suffix {
            "Easy" | "Medium" | "Hard" => "Standard",
            "CHIMPS" => "Clicks",
            other => other,
        };
        let mode_label = self.loc.get(&format!("Mode {selected_mode}")).cloned().unwrap_or_else(|| suffix.to_owned());
        let title = self.loc.get("Co-op").cloned().unwrap_or_else(|| "Co-op".to_owned());
        let tpl = self.loc.get("CoopTriggerText").cloned()
            .unwrap_or_else(|| "All Co-op games share cash and hero xp evenly. For this game, you are playing: {0} - {1}".to_owned());
        let body = tpl.replace("\\n", "\n").replace("{0}", &diff_label).replace("{1}", &mode_label);
        self.enqueue(Kind::Coop { title, body });
    }

    fn enqueue(&mut self, kind: Kind) {
        if self.open.is_none() {
            self.prepare_open(kind);
        } else {
            self.queue.push_back(kind);
        }
    }

    fn prepare_open(&mut self, kind: Kind) {
        let (title, body) = match &kind {
            Kind::Event { key, body, .. } => (self.text(&format!("{key}title")), body.clone().unwrap_or_else(|| self.text(&format!("{key}description")))),
            Kind::Coop { title, body } => (title.clone(), body.clone()),
            Kind::Apopalypse => (self.text("et_apopalypsetitle"), self.text("et_apopalypsedescription")),
        };
        let ok = self.loc.get("OK").cloned().unwrap_or_else(|| "OK".to_owned());
        let (node, rt, prefix, icon) = match &kind {
            Kind::Event { image, .. } => (self.event.as_mut(), &self.event_rt, "AnimatedObject", *image),
            Kind::Coop { .. } => (self.event.as_mut(), &self.event_rt, "AnimatedObject", "CoOpIcon"),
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
        let is_coop = matches!(open.kind, Kind::Coop { .. });
        let delay = if apop { 0.0 } else if is_coop { COOP_DELAY } else { EVENT_DELAY };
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
                    if let Some(next) = self.queue.pop_front() {
                        self.prepare_open(next);
                    }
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
        crate::controller::curtain();
        draw_tree(n, full, ctx);
        if open.closing.is_none() {
            let pressed = if apop { n.clicked("AnimatedObject/PlayButton") } else { n.clicked("AnimatedObject/Buttons/OKButton") };
            if pressed {
                open.closing = Some(now);
                answer = Some(if apop { Answer::StartRounds } else if is_coop { Answer::CoopOk } else { Answer::Ok });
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

    #[test]
    fn coop_popup_queues_behind_chimps_and_formats_modes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("ui/prefabs/FirstTimePanel.json").exists() {
            return;
        }
        let loc = HashMap::from([
            ("Co-op".to_owned(), "Co-op".to_owned()),
            ("CoopTriggerText".to_owned(), "All Co-op games share cash and hero xp evenly. For this game, you are playing: {0} - {1}".to_owned()),
            ("Hard".to_owned(), "Hard".to_owned()),
            ("Easy".to_owned(), "Easy".to_owned()),
            ("Mode Clicks".to_owned(), "CHIMPS".to_owned()),
            ("Mode Standard".to_owned(), "Standard".to_owned()),
            ("et_clickstitle".to_owned(), "C.H.I.M.P.S.".to_owned()),
            ("et_clicksdescription".to_owned(), "No Continues".to_owned()),
        ]);
        let mut p = ModePopup::load(&root.join("ui/prefabs"), &loc);
        // On co-op CHIMPS, CheckGameType opens CHIMPS first and ShowYourAreaOnLoadPopup queues Co-op next.
        p.start("CHIMPS", false, 5, 650.0);
        p.start_coop("Hard", "CHIMPS");
        assert!(matches!(p.open.as_ref().map(|o| &o.kind), Some(Kind::Event { key: "et_clicks", .. })));
        assert_eq!(p.queue.len(), 1);
        assert_eq!(
            p.queue.front(),
            Some(&Kind::Coop {
                title: "Co-op".to_owned(),
                body: "All Co-op games share cash and hero xp evenly. For this game, you are playing: Hard - CHIMPS".to_owned(),
            })
        );
        // When there is no mode popup (Standard), Co-op opens directly.
        p.start("Easy", false, 0, 650.0);
        p.start_coop("Easy", "Easy");
        assert_eq!(
            p.open.as_ref().map(|o| &o.kind),
            Some(&Kind::Coop {
                title: "Co-op".to_owned(),
                body: "All Co-op games share cash and hero xp evenly. For this game, you are playing: Easy - Standard".to_owned(),
            })
        );
        assert!(p.queue.is_empty());
    }
}

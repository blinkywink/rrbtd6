//! The map obstacle popup: UI_New.InGame.Removables.RemovablePanel (prefab RemovablePanel, under
//! InGame/UIRect). "Remove for $n" (costTxt) over MainBGPanelBlue, Cancel (RedBtn / CloseIcon) and
//! Confirm (GreenBtn / TickWhite), with a full-UIRect tint (its Background) behind it.
//!
//! VERIFIED-DECOMP RemovablePanel.OnSelectionChanged @0x180e57c70: the selected MapInteractable's
//! position goes through InGame.GetUIFromWorld into panelRect (PanelAnim)'s position, then
//! ShowPanel(true). The rest from the recordings obstacle_ui_{open,buy,poor,cancel} (Cracked):
//! the tint is on from the first frame after the tap (alpha 0.498 of its Image colour, the whole
//! UIRect: HUD and tapped rock included) and off on the frame after Confirm / Cancel; the panel's
//! scale follows the RemovableAnim Open / Close clips; with too little cash Confirm takes
//! GlobalButtonAnimation's Disabled pose and does nothing ("# mappanel ... interactable 0").
use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use serde_json::Value;
use std::path::Path;

const PANEL: &str = "PanelAnim/Panel";
const CONFIRM: &str = "PanelAnim/Panel/Buttons/Confirm";
const CANCEL: &str = "PanelAnim/Panel/Buttons/Cancel";
const TEXT: &str = "PanelAnim/Panel/TextLayoutGroup/Text";

/// What the panel shows: the cost, whether the cash covers it, and the screen point (px) of the
/// selected removeable.
#[derive(Clone, Copy, PartialEq)]
pub struct Shown {
    pub cost: i32,
    pub afford: bool,
    pub at: Vec2,
}

pub struct RemovablePanel {
    node: Option<Node>,
    runtime: Value,
    /// The open selection and when its Open clip started (`clock`).
    open: Option<(Shown, f64)>,
    /// The last selection, playing its Close clip since then.
    closing: Option<(Shown, f64)>,
    /// A press the autotest makes this frame (RRBTD6_OBSTACLE_TEST).
    pub forced: Option<Press>,
    /// The clips' clock (seconds; 1/60 a frame under RRBTD6_AUTOTEST, as the recordings).
    clock: f64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Press {
    Confirm,
    Cancel,
}

impl RemovablePanel {
    pub fn load(root: &Path) -> Self {
        let mut runtime: Value = std::fs::read_to_string(root.join("ui/runtime/RemovablePanel.json")).ok()
            .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        // The clips name paths from the prefab root.
        for animator in runtime["animators"].as_array_mut().into_iter().flatten() {
            for clip in animator["clips"].as_array_mut().into_iter().flatten() {
                for binding in clip["bindings"].as_array_mut().into_iter().flatten() {
                    if let Some(p) = binding["path"].as_str().and_then(|p| p.strip_prefix("RemovablePanel/")) {
                        binding["path"] = p.to_owned().into();
                    }
                }
            }
        }
        let node = Node::load(&root.join("ui/prefabs/RemovablePanel.json")).map(|mut n| {
            // Stretched over the UIRect (the dump keeps the root's laid-out size).
            n.rt.amin = Vec2::ZERO;
            n.rt.amax = Vec2::ONE;
            n.rt.pos = Vec2::ZERO;
            n.rt.size = Vec2::ZERO;
            n.active = true;
            // confirmJewelIcon / cancelJewelIcon: the gamepad's button glyphs (no sprite in the
            // prefab; IsGamepad), not shown with a mouse (the recordings).
            n.set_active(&format!("{CONFIRM}/Jewel"), false);
            n.set_active(&format!("{CANCEL}/Jewel"), false);
            n
        });
        Self { node, runtime, open: None, closing: None, forced: None, clock: 0.0 }
    }

    /// The cost on the panel, open or closing (Close keeps the last text).
    pub fn cost(&self) -> Option<i32> {
        self.open.or(self.closing).map(|(w, _)| w.cost)
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// One animator's clip (both buttons share the GlobalButtonAnimation controller).
    fn pose(node: &mut Node, runtime: &Value, path: &str, clip: &str) {
        let Some(a) = runtime["animators"].as_array().into_iter().flatten()
            .find(|a| a["path"].as_str() == Some(&format!("RemovablePanel/{path}"))) else { return };
        let one = serde_json::json!({ "animators": [a] });
        crate::frontend::apply_animation(node, &one, a["controller"].as_str().unwrap_or(""), clip, None);
    }

    /// Draws the panel (over the whole HUD) for `want`; a press on its buttons.
    pub fn draw(&mut self, want: Option<Shown>, label: &str, full: R, ctx: &mut Ctx) -> Option<Press> {
        self.clock += if std::env::var_os("RRBTD6_AUTOTEST").is_some() { 1.0 / 60.0 } else { get_frame_time() as f64 };
        let now = self.clock;
        match (want, self.open) {
            (Some(w), Some((_, t))) => self.open = Some((w, t)),
            (Some(w), None) => {
                self.open = Some((w, now));
                self.closing = None;
            }
            (None, Some((w, _))) => {
                self.open = None;
                self.closing = Some((w, now));
            }
            (None, None) => {}
        }
        let (shown, start, clip) = match (self.open, self.closing) {
            (Some((w, t)), _) => (w, t, "Open"),
            (None, Some((w, t))) => (w, t, "Close"),
            _ => return None,
        };
        let node = self.node.as_mut()?;
        node.set_active("Background", self.open.is_some());
        // panelRect = PanelAnim, at the removeable's UI point (anchors at the UIRect's centre).
        let canvas = vec2(shown.at.x / ctx.scale, ctx.canvas_h - shown.at.y / ctx.scale);
        if let Some(p) = node.find_mut("PanelAnim") {
            p.rt.pos = canvas - (full.min + full.size * 0.5);
        }
        let done = crate::frontend::apply_animation(node, &self.runtime, "RemovableAnim", clip, Some((now - start) as f32));
        if clip == "Close" && done {
            node.set_active(PANEL, false);
            self.closing = None;
        }
        node.set_text(TEXT, label);
        Self::pose(node, &self.runtime, CONFIRM, if shown.afford { "Normal" } else { "Disabled" });
        draw_tree(node, full, ctx);
        if self.open.is_none() {
            return None;
        }
        let forced = self.forced.take();
        if forced == Some(Press::Cancel) || node.clicked(CANCEL) {
            return Some(Press::Cancel);
        }
        if forced == Some(Press::Confirm) || node.clicked(CONFIRM) {
            // Not interactable without the cash: the press closes the panel all the same
            // (obstacle_ui_poor: "interactable 0", cash unchanged, the tint off on the next frame).
            return Some(if shown.afford { Press::Confirm } else { Press::Cancel });
        }
        None
    }

    /// The open panel takes presses on its box.
    pub fn blocks(&self, p: Vec2) -> bool {
        self.open.is_some() && self.node.as_ref().and_then(|n| n.rect(PANEL)).is_some_and(|r| r.contains(p))
    }
}

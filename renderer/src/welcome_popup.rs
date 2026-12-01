//! Not in BTD6 (see DEVIATIONS.md): the first time the game is opened, the home screen shows a
//! CommonPopup with a few pages: a welcome, how RustTD6 differs, and a choice of RustTD6 Utility
//! switches (all Monkey Knowledge, infinite Monkey Money, infinite Powers; all on to start with),
//! with where to change them later (Mods > RustTD6 Utility). settings.json "welcome_v2_seen"
//! remembers it was finished; RRBTD6_WELCOME shows it again (screenshots). The same popup shows
//! other one-button notes (`show`).

use crate::uitree::{block_input, draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::path::Path;

const LAYOUT: &str = "AnimatedObject/Layout";
/// Popup.TransitionAnim.Scale: seconds the popup takes to scale in (as the support popup).
const OPEN_SECS: f64 = 0.25;
const SEEN: &str = "welcome_v2_seen";
/// Title, body, confirm label of each page; the last page has the switches.
const PAGES: [(&str, &str, &str); 3] = [
    ("Welcome to RUSTTD6!",
     "RUSTTD6 is Bloons TD 6, rebuilt to run from your own copy of the game. Every tower, upgrade, \
hero and Trophy Store item is already yours.",
     "Next"),
    ("What's different",
     "Games play exactly as in BTD6. You earn Monkey Money from maps and XP and Knowledge points by \
ranking up, as in BTD6, and spend them on Powers and Monkey Knowledge. Mods can change \
single-player games, but never co-op rooms or events.",
     "Next"),
    ("Choose how you play",
     "Skip the grind, or turn these off to earn everything yourself. You can change them any time: \
Mods (home screen) > RustTD6 Utility.",
     "Let's Go!"),
];
/// The switches the last page offers (RustTD6 Utility keys), all on at first.
pub const CHOICES: [(&str, &str); 3] = [
    ("all_knowledge", "All Monkey Knowledge"),
    ("infinite_monkey_money", "Infinite Monkey Money"),
    ("infinite_powers", "Infinite Powers"),
];
const SWITCHES: &str = "AnimatedObject/Layout/Switches";

pub struct WelcomePopup {
    node: Option<Node>,
    opened_at: Option<f64>,
    /// Shown (or not needed) already this run.
    decided: bool,
    /// Showing something else (`show`), not the welcome.
    other: bool,
    page: usize,
    /// The last page's choices, CHOICES order.
    pub choices: [bool; CHOICES.len()],
}

fn panel(name: &str, size: Vec2, color: Color, sprite: &str) -> Node {
    Node::from_json(&serde_json::json!({"name":name,"active":true,"rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.5],"size":[size.x,size.y],"scale":[1,1]},
        "comps":[{"type":"Image","enabled":true,"sprite":sprite,"m_Type":1,"color":[color.r,color.g,color.b,color.a]}]}))
}

fn place(node: &mut Node, anchor: Vec2, pivot: Vec2, pos: Vec2, size: Vec2) {
    node.rt.amin = anchor;
    node.rt.amax = anchor;
    node.rt.pivot = pivot;
    node.rt.pos = pos;
    node.rt.size = size;
    node.rt.scale = Vec2::ONE;
}

impl WelcomePopup {
    pub fn load(prefabs: &Path) -> Self {
        let node = Node::load(&prefabs.join("CommonPopup.json")).map(|mut n| {
            for p in ["Buttons/ConfirmButton/CashInfo", "CashInfo", "UserId", "GameVersion", "Cross", "Tick", "Spinner"] {
                n.set_active(&format!("{LAYOUT}/{p}"), false);
            }
            n.hide_named(&["Jewel"]);
            if let Some(b) = n.find_mut(&format!("{LAYOUT}/Body")).and_then(|b| b.txt.as_mut()) {
                b.size = 64.0;
            }
            // The switch rows (built in `layout_page`), between the body and the buttons.
            let body = n.find_mut(&format!("{LAYOUT}/Body")).cloned();
            if let (Some(layout), Some(body)) = (n.find_mut(LAYOUT), body) {
                let mut rows = Node::from_json(&serde_json::json!({"name":"Switches","active":false}));
                let h = 190.0 * CHOICES.len() as f32;
                rows.rt.size = vec2(1800.0, h);
                rows.le_pref = vec2(1800.0, h);
                for (i, (key, label)) in CHOICES.iter().enumerate() {
                    let mut row = Node::from_json(&serde_json::json!({"name":format!("sw_{key}"),"active":true}));
                    place(&mut row, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -190.0 * i as f32), vec2(1600.0, 170.0));
                    let mut text = body.clone();
                    text.name = "Label".into();
                    place(&mut text, vec2(0.0, 0.5), vec2(0.0, 0.5), Vec2::ZERO, vec2(1150.0, 160.0));
                    if let Some(t) = &mut text.txt {
                        t.text = label.to_string();
                        t.h = 1;
                        t.v = 512;
                        t.size = 72.0;
                        t.auto = false;
                    }
                    row.children.push(text);
                    let mut toggle = Node::from_json(&serde_json::json!({"name":"Toggle","active":true}));
                    place(&mut toggle, vec2(1.0, 0.5), vec2(1.0, 0.5), vec2(-60.0, 0.0), vec2(330.0, 150.0));
                    toggle.children = vec![panel("Bg", vec2(250.0, 85.0), WHITE, "SmallSquareWhite"), panel("Knob", vec2(150.0, 150.0), WHITE, "BlueBtnCircleSmall")];
                    row.children.push(toggle);
                    rows.children.push(row);
                }
                let at = layout.children.iter().position(|c| c.name == "Body").map_or(layout.children.len(), |i| i + 1);
                layout.children.insert(at, rows);
            }
            n
        });
        let mut w = Self { node, opened_at: None, decided: false, other: false, page: 0, choices: [true; CHOICES.len()] };
        w.layout_page();
        w
    }

    /// Texts, buttons and switches for the current page.
    fn layout_page(&mut self) {
        let (page, choices) = (self.page, self.choices);
        let Some(n) = self.node.as_mut() else { return };
        let (title, body, confirm) = PAGES[page];
        n.set_text(&format!("{LAYOUT}/Banner/Title"), title);
        n.set_text(&format!("{LAYOUT}/Body"), body);
        n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), confirm);
        n.set_text(&format!("{LAYOUT}/Buttons/CancelButton/CancelText"), "Back");
        n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), page > 0);
        n.set_active(SWITCHES, page + 1 == PAGES.len());
        for (i, (key, _)) in CHOICES.iter().enumerate() {
            let on = choices[i];
            if let Some(bg) = n.find_mut(&format!("{SWITCHES}/sw_{key}/Toggle/Bg")).and_then(|b| b.img.as_mut()) {
                bg.color = if on { Color::from_rgba(129, 255, 0, 255) } else { Color::from_rgba(56, 32, 15, 255) };
            }
            if let Some(k) = n.find_mut(&format!("{SWITCHES}/sw_{key}/Toggle/Knob")) {
                k.rt.pos.x = if on { 80.0 } else { -80.0 };
            }
        }
    }

    /// On the home screen: opens the popup once, the first time the game is run (or the first
    /// time since these pages were added).
    pub fn maybe_open(&mut self, root: &Path) {
        if self.decided {
            return;
        }
        self.decided = true;
        let seen = crate::read_settings(root)[SEEN] == true;
        let forced = std::env::var_os("RRBTD6_WELCOME").is_some();
        if (!seen && std::env::var_os("RRBTD6_AUTOTEST").is_none()) || forced {
            self.opened_at = Some(get_time());
        }
    }

    /// The same popup for other one-button notes (a co-op player's profile).
    pub fn show(&mut self, title: &str, body: &str) {
        if let Some(n) = self.node.as_mut() {
            n.set_text(&format!("{LAYOUT}/Banner/Title"), title);
            n.set_text(&format!("{LAYOUT}/Body"), body);
            n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), "OK");
            n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), false);
            n.set_active(SWITCHES, false);
            self.opened_at = Some(get_time());
            self.other = true;
        }
    }

    /// Whether the popup open now is the welcome (finishing it is remembered).
    pub fn is_welcome(&self) -> bool {
        !self.other
    }

    /// Saves the choices and that the welcome was finished: the switches go into settings'
    /// mod_switches for RustTD6 Utility, which is enabled when any is on.
    pub fn finish(&self, root: &Path) {
        save_choices(root, &self.choices);
        crate::modding::refresh_utility(root);
    }

    pub fn is_open(&self) -> bool {
        self.opened_at.is_some() && self.node.is_some()
    }

    /// Draws the popup over the dimmed screen; true on the frame the welcome is finished (or a
    /// note closed).
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> bool {
        let Some(opened) = self.opened_at else { return false };
        let last = self.page + 1 == PAGES.len();
        let Some(n) = self.node.as_mut() else { return false };
        let k = ((get_time() - opened) / OPEN_SECS).clamp(0.0, 1.0) as f32;
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        // Scale in with a little overshoot.
        let back = 1.70158;
        let e = 1.0 + (back + 1.0) * (k - 1.0).powi(3) + back * (k - 1.0).powi(2);
        if let Some(a) = n.find_mut("AnimatedObject") {
            a.rt.scale = vec2(e, e);
        }
        block_input(false);
        draw_tree(n, full, ctx);
        let ready = k >= 1.0;
        let confirm = ready && (n.clicked(&format!("{LAYOUT}/Buttons/ConfirmButton")) || is_key_pressed(KeyCode::Enter));
        let escape = ready && is_key_pressed(KeyCode::Escape);
        if self.other {
            let closed = confirm || escape;
            if closed {
                self.opened_at = None;
                self.other = false;
                self.layout_page();
            }
            block_input(!closed);
            return false;
        }
        let back = ready && self.page > 0 && n.clicked(&format!("{LAYOUT}/Buttons/CancelButton"));
        let toggled = if ready && last {
            CHOICES.iter().position(|(key, _)| n.clicked(&format!("{SWITCHES}/sw_{key}")))
        } else {
            None
        };
        // (Escape skips to the end with the choices as they are.)
        let finished = (confirm && last) || escape;
        if let Some(i) = toggled {
            self.choices[i] = !self.choices[i];
            self.layout_page();
        } else if back {
            self.page -= 1;
            self.layout_page();
        } else if confirm && !last {
            self.page += 1;
            self.layout_page();
        }
        if finished {
            self.opened_at = None;
            self.page = 0;
            self.layout_page();
        }
        block_input(!finished);
        finished
    }
}

/// Writes the welcome's choices to settings.json (mod_switches for rusttd6-utility, "mods" with
/// it enabled when any is on) and marks the welcome seen.
pub fn save_choices(root: &Path, choices: &[bool; CHOICES.len()]) {
    let path = root.join("settings.json");
    let mut v: serde_json::Value = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({});
    }
    const ID: &str = "rusttd6-utility";
    if !v["mod_switches"].is_object() {
        v["mod_switches"] = serde_json::json!({});
    }
    if !v["mod_switches"][ID].is_object() {
        v["mod_switches"][ID] = serde_json::json!({});
    }
    for (i, (key, _)) in CHOICES.iter().enumerate() {
        v["mod_switches"][ID][*key] = serde_json::Value::Bool(choices[i]);
    }
    if choices.iter().any(|&c| c) {
        if !v["mods"].is_array() {
            v["mods"] = serde_json::json!([]);
        }
        let mods = v["mods"].as_array_mut().unwrap();
        if !mods.iter().any(|m| m == ID) {
            mods.push(serde_json::json!(ID));
        }
    }
    v[SEEN] = serde_json::Value::Bool(true);
    let _ = std::fs::write(path, v.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_choices_turn_on_rusttd6_utility_switches() {
        let root = std::env::temp_dir().join(format!("rrbtd6-welcome-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("settings.json"), r#"{"mods":["other"],"mod_switches":{"rusttd6-utility":{"infinite_cash":true}}}"#).unwrap();
        save_choices(&root, &[true, false, true]);
        let v = crate::read_settings(&root);
        assert_eq!(v["mods"], serde_json::json!(["other", "rusttd6-utility"]));
        let sw = &v["mod_switches"]["rusttd6-utility"];
        assert_eq!((sw["all_knowledge"].as_bool(), sw["infinite_monkey_money"].as_bool(), sw["infinite_powers"].as_bool(), sw["infinite_cash"].as_bool()),
            (Some(true), Some(false), Some(true), Some(true)));
        assert_eq!(v[SEEN], true);
        // All off: the mod isn't switched on for it.
        std::fs::write(root.join("settings.json"), "{}").unwrap();
        save_choices(&root, &[false, false, false]);
        assert!(crate::read_settings(&root)["mods"].is_null());
        let _ = std::fs::remove_dir_all(&root);
    }
}

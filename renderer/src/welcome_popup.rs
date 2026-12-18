//! Not in BTD6 (see DEVIATIONS.md): the first time the game is opened, the home screen shows a
//! CommonPopup with a carousel of four cards: the player's name (a text field prefilled with the
//! profile's, saved to it on Let's Go!), what RustTD6 is, how it differs, and a choice of
//! RustTD6 Utility switches (all Monkey Knowledge, infinite Monkey Money, infinite Powers; all on
//! to start with), with where to change them later (Mods > RustTD6 Utility). The carousel's
//! arrows and page pips are BTD6's own, from the home screen's featured-events banner
//! (GameEventsUI FeaturedBanner). settings.json "welcome_v2_seen" remembers it was finished;
//! RRBTD6_WELCOME shows it again (screenshots). The same popup shows other one-button notes
//! (`show`).

use crate::uitree::{block_input, draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::path::Path;

const LAYOUT: &str = "AnimatedObject/Layout";
const CARD: &str = "AnimatedObject/Layout/Card";
const PANEL: &str = "AnimatedObject/Layout/Card/Panel";
const SWITCHES: &str = "AnimatedObject/Layout/Card/Panel/Switches";
const PIPS: &str = "AnimatedObject/Layout/Card/PagePips";
const NAME_BOX: &str = "AnimatedObject/Layout/Card/Panel/NameBox";
const NAME_HINT: &str = "AnimatedObject/Layout/Card/Panel/Hint";
const NAME_MAX: usize = 24;
const PREV: &str = "AnimatedObject/Layout/Card/ArrowPrev";
const NEXT: &str = "AnimatedObject/Layout/Card/ArrowNext";
/// Popup.TransitionAnim.Scale: seconds the popup takes to scale in (as the support popup).
const OPEN_SECS: f64 = 0.25;
const SEEN: &str = "welcome_v2_seen";
/// The popup's width for the welcome (CommonPopup's own 2100 for notes); the banner is 100 wider,
/// as in the prefab.
const WELCOME_W: f32 = 2360.0;
const NOTE_W: f32 = 2100.0;
/// The card (an inset panel) and, under it, the page pips; the arrows sit either side of it.
const PANEL_W: f32 = 1850.0;
const PANEL_H: f32 = 1000.0;
const CARD_H: f32 = 1150.0;
const ARROW_X: f32 = PANEL_W / 2.0 + 125.0;
/// The switch rows on the last card: top of the first, height, gap and width.
const ROWS_TOP: f32 = 400.0;
const ROW_H: f32 = 170.0;
const ROW_GAP: f32 = 25.0;
const ROW_W: f32 = 1600.0;
/// Each card's title: plain text at its top (no ribbon banner, no logo glyph).
const TITLE_Y: f32 = -40.0;
const TITLE_H: f32 = 130.0;
/// Title, body, confirm label of each page; the first asks the name, the last has the switches.
const PAGES: [(&str, &str, &str); 4] = [
    ("Welcome to RustTD6!",
     "Let's get started. What's your name?",
     "Next"),
    ("What is RustTD6?",
     "RustTD6 makes BTD6 yours: it runs faster and is far more customizable.",
     "Next"),
    ("What's different",
     "Some things work a little differently here.",
     "Next"),
    ("Choose how you play",
     "Skip the grind, or turn these off to earn everything yourself. You can change them any time: \
Mods (home screen) > RustTD6 Utility.",
     "Let's Go!"),
];
/// Each card's pictures (sprite, centre x from the card's left, centre y, width, height): the
/// tutorial monkey says hello; Monkey Money, Knowledge and Mods for what's different.
const ART: [&[(&str, [f32; 4])]; 4] = [
    &[],
    &[],
    &[],
    &[],
];
/// The info cards' rows (picture, one line), from the website's About and FAQ: what RustTD6
/// is, then how it differs from BTD6.
const ROWS: [&[(&str, &str)]; 4] = [
    &[],
    &[("MainMenuUiAtlas/OptionsBtn", "Configure everything from Settings > Advanced."),
      ("MainMenuUiAtlas/CoopQuickMatchBtn", "Private co-op with friends, with your mods shared with everyone."),
      ("MainMenuUiAtlas/MagicBtn", "Add mods for new towers, bloons, rounds and modes, or make your own.")],
    &[("MainMenuUiAtlas/HomeMonkeysBtn", "Every tower, upgrade and hero is unlocked from the start."),
      ("MainMenuUiAtlas/LeaderboardsBtn", "In-game purchases and all competitive modes have been removed. You can still play bosses."),
      ("MainMenuUiAtlas/SaveGameIcon", "Your BTD6 save and account are never touched. RustTD6 keeps its own progress.")],
    &[],
];

/// The switches the last page offers (RustTD6 Utility keys), all on at first.
pub const CHOICES: [(&str, &str); 3] = [
    ("all_knowledge", "All Monkey Knowledge"),
    ("infinite_monkey_money", "Infinite Monkey Money"),
    ("infinite_powers", "Infinite Powers"),
];

/// The game sprite for a RustTD6 Utility switch (the Monkey Knowledge / Monkey Money shop
/// pictures, the Powers icon...), shown beside it here and on the Mods screen.
pub fn switch_icon(key: &str) -> Option<&'static str> {
    Some(match key {
        "all_knowledge" => "KnowledgePointShop",
        "infinite_monkey_money" => "MonkeyMoneyShop",
        "infinite_powers" => "Ui/PowersIcon",
        "unlimited_knowledge" => "Ui/KnowledgeIcon",
        "free_continues" => "IngameUi/ContinueIcon",
        "infinite_cash" => "Ui/CoinIcon",
        "infinite_lives" => "Ui/LivesIcon",
        _ => return None,
    })
}

/// BTD6's carousel controls, from the featured-events banner (GameEventsUI
/// Content/FeaturedBanner): ArrowPrev / ArrowNext (NextArrowSmallYellow, the previous one
/// mirrored) and PagePips (a GridLayoutGroup of PagePipOff pips, each with an On child,
/// PagePipOn).
#[derive(Clone)]
pub struct Carousel {
    pub prev: Node,
    pub next: Node,
    pub pips: Node,
}

impl Carousel {
    /// The banner's own nodes, or the same built by hand when GameEventsUI isn't there.
    pub fn load(prefabs: &Path) -> Self {
        let banner = Node::load(&prefabs.join("GameEventsUI.json"))
            .and_then(|n| n.find("Canvas/GameEventsScreen/Content/FeaturedBanner").cloned());
        let part = |p: &str| banner.as_ref().and_then(|b| b.find(p).cloned());
        match (part("Buttons/ArrowPrev"), part("Buttons/ArrowNext"), part("PagePips")) {
            (Some(prev), Some(next), Some(pips)) if pips.children.first().is_some_and(|p| p.find("On").is_some()) => Self { prev, next, pips },
            _ => Self::built(),
        }
    }

    /// The banner's controls as the prefab has them (sizes, sprites, the pips' grid).
    pub fn built() -> Self {
        let arrow = |name: &str, flip: f32| Node::from_json(&serde_json::json!({"name":name,"active":true,
            "rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.5],"size":[90,90],"scale":[1,1]},
            "comps":[{"type":"Button","enabled":true}],
            "children":[{"name":"Image","active":true,"rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.5],"size":[100,100],"scale":[flip,1]},
                "comps":[{"type":"Image","enabled":true,"sprite":"NextArrowSmallYellow","m_Type":0}]}]}));
        let pips = Node::from_json(&serde_json::json!({"name":"PagePips","active":true,
            "rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.0],"size":[2617,64],"scale":[1,1]},
            "comps":[{"type":"GridLayoutGroup","enabled":true,"m_CellSize":{"x":50,"y":50},"m_Spacing":{"x":25,"y":0},"m_ChildAlignment":4,"m_Constraint":2,"m_ConstraintCount":1}],
            "children":[{"name":"PipObject","active":true,"rect":{"anchor_min":[0,0],"anchor_max":[0,0],"pivot":[0.5,0.5],"size":[0,0],"scale":[1,1]},
                "comps":[{"type":"Image","enabled":true,"sprite":"PagePipOff","m_Type":0}],
                "children":[{"name":"On","active":true,"rect":{"anchor_min":[0,0],"anchor_max":[1,1],"pivot":[0.5,0.5],"size":[0,0],"scale":[1,1]},
                    "comps":[{"type":"Image","enabled":true,"sprite":"PagePipOn","m_Type":0}]}]}]}));
        Self { prev: arrow("ArrowPrev", -1.0), next: arrow("ArrowNext", 1.0), pips }
    }

    /// An arrow named `name` at `pos` (anchored as `anchor`), its picture `image` across and its
    /// hit box `hit` (as the banner's tall Hit graphic).
    pub fn arrow(&self, next: bool, name: &str, anchor: Vec2, pos: Vec2, image: f32, hit: Vec2) -> Node {
        let mut a = if next { self.next.clone() } else { self.prev.clone() };
        a.name = name.into();
        a.active = true;
        place(&mut a, anchor, vec2(0.5, 0.5), pos, hit);
        if let Some(i) = a.find_mut("Image") {
            i.rt.size = vec2(image, image);
        }
        // (The Hit graphic draws nothing; the node's own rect is what's clicked.)
        a.children.retain(|c| c.name != "Hit");
        a
    }

    /// `n` pips named Pip0.., the `at`th lit.
    pub fn pips(&self, name: &str, n: usize, at: usize) -> Node {
        let mut p = self.pips.clone();
        p.name = name.into();
        p.active = true;
        let pip = p.children.first().cloned();
        p.children = (0..n).filter_map(|i| {
            let mut c = pip.clone()?;
            c.name = format!("Pip{i}");
            c.active = true;
            c.button = true;
            c.set_active("On", i == at);
            Some(c)
        }).collect();
        p
    }
}

pub struct WelcomePopup {
    node: Option<Node>,
    /// The card text's look (CommonPopup's Body) and the name field (with a Text child).
    body: Option<Node>,
    field: Node,
    /// The name being typed (the profile's at first); shown as not allowed after a try.
    pub name: String,
    name_error: bool,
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

fn picture(name: &str, sprite: &str) -> Node {
    Node::from_json(&serde_json::json!({"name":name,"active":true,"rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.5],"size":[100,100],"scale":[1,1]},
        "comps":[{"type":"Image","enabled":true,"sprite":sprite,"m_Type":0,"m_PreserveAspect":1}]}))
}

fn place(node: &mut Node, anchor: Vec2, pivot: Vec2, pos: Vec2, size: Vec2) {
    node.rt.amin = anchor;
    node.rt.amax = anchor;
    node.rt.pivot = pivot;
    node.rt.pos = pos;
    node.rt.size = size;
    node.rt.scale = Vec2::ONE;
}

/// A text in the Body's font: left (h 1) or centred (h 2), shrinking to fit its box.
fn text(body: &Node, name: &str, value: &str, h: i64, size: f32, min: f32, wrap: bool) -> Node {
    let mut t = body.clone();
    t.name = name.into();
    t.active = true;
    if let Some(x) = &mut t.txt {
        x.text = value.into();
        x.h = h;
        x.v = 512;
        x.size = size;
        x.max = size;
        x.min = min;
        x.auto = true;
        x.wrap = wrap;
    }
    t
}

/// The ON / OFF switch (the Extras toggle's track and knob, as on the Mods screen).
fn paint_switch(toggle: &mut Node, on: bool) {
    if let Some(bg) = toggle.find_mut("Bg").and_then(|b| b.img.as_mut()) {
        bg.color = if on { Color::from_rgba(129, 255, 0, 255) } else { Color::from_rgba(56, 32, 15, 255) };
    }
    if let Some(k) = toggle.find_mut("Knob") {
        k.rt.pos.x = if on { 80.0 } else { -80.0 };
    }
}

/// A card's contents (the inset panel's children): its pictures and text, or on the last
/// card the text over the switch rows.
fn card_contents(body: &Node, field: &Node, page: usize, choices: &[bool; CHOICES.len()]) -> Vec<Node> {
    let (title, words, _) = PAGES[page];
    let (title, words) = (crate::lang::ours(title), crate::lang::ours(words));
    let (title, words) = (title.as_str(), words.as_str());
    let mut out = Vec::new();
    let mut head = text(body, "Title", title, 2, 96.0, 64.0, false);
    place(&mut head, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, TITLE_Y), vec2(ROW_W, TITLE_H));
    out.push(head);
    if page == 0 {
        // The question, the name field (LinkAccountUI's input box) and a hint (only for a bad
        // name) under it, centred in the card.
        let mut t = text(body, "Text", words, 2, 80.0, 50.0, true);
        place(&mut t, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -440.0), vec2(ROW_W, 150.0));
        out.push(t);
        let mut f = field.clone();
        f.name = "NameBox".into();
        f.active = true;
        place(&mut f, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -610.0), vec2(1200.0, 170.0));
        f.button = true;
        out.push(f);
        let mut hint = text(body, "Hint", "", 2, 46.0, 34.0, true);
        place(&mut hint, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -800.0), vec2(ROW_W, 90.0));
        out.push(hint);
        return out;
    }
    if !ROWS[page].is_empty() {
        // A headline, then a row each: its picture beside one line.
        // (Fewer rows sit lower, so a short card's content is centred, not top-heavy.)
        let drop = 107.5 * (3 - ROWS[page].len().min(3)) as f32;
        let mut t = text(body, "Text", words, 2, 64.0, 44.0, true);
        place(&mut t, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -190.0 - drop), vec2(ROW_W, 110.0));
        out.push(t);
        for (i, (sprite, line)) in ROWS[page].iter().enumerate() {
            let mut row = panel(&format!("Diff{i}"), vec2(ROW_W, 190.0), Color::new(0.0, 0.0, 0.0, 0.16), "SmallSquareWhiteRound");
            place(&mut row, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -330.0 - drop - 215.0 * i as f32), vec2(ROW_W, 190.0));
            let mut icon = picture("Icon", sprite);
            place(&mut icon, vec2(0.0, 0.5), vec2(0.5, 0.5), vec2(115.0, 0.0), vec2(160.0, 160.0));
            row.children.push(icon);
            let mut l = text(body, "Line", &crate::lang::ours(line), 1, 54.0, 36.0, true);
            place(&mut l, vec2(0.0, 0.5), vec2(0.0, 0.5), vec2(230.0, 0.0), vec2(ROW_W - 270.0, 175.0));
            row.children.push(l);
            out.push(row);
        }
        return out;
    }
    for (i, (sprite, [x, y, w, h])) in ART[page].iter().enumerate() {
        let mut p = picture(&format!("Art{i}"), sprite);
        place(&mut p, vec2(0.0, 0.5), vec2(0.5, 0.5), vec2(*x, *y), vec2(*w, *h));
        out.push(p);
    }
    if page + 1 < PAGES.len() {
        let mut t = text(body, "Text", words, 1, 68.0, 44.0, true);
        place(&mut t, vec2(0.0, 0.5), vec2(0.0, 0.5), vec2(680.0, 0.0), vec2(PANEL_W - 680.0 - 110.0, PANEL_H - 160.0));
        out.push(t);
        return out;
    }
    let mut t = text(body, "Text", words, 2, 52.0, 36.0, true);
    place(&mut t, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -180.0), vec2(ROW_W + 100.0, ROWS_TOP - 200.0));
    out.push(t);
    let mut rows = Node::from_json(&serde_json::json!({"name":"Switches","active":true}));
    place(&mut rows, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -ROWS_TOP), vec2(ROW_W, ROW_H * CHOICES.len() as f32 + ROW_GAP * (CHOICES.len() - 1) as f32));
    for (i, (key, label)) in CHOICES.iter().enumerate() {
        // Each row a dark strip: the switch's icon, its name, its switch; the whole row toggles.
        let mut row = panel(&format!("sw_{key}"), vec2(ROW_W, ROW_H), Color::new(0.0, 0.0, 0.0, 0.22), "SmallSquareWhiteRound");
        place(&mut row, vec2(0.5, 1.0), vec2(0.5, 1.0), vec2(0.0, -(ROW_H + ROW_GAP) * i as f32), vec2(ROW_W, ROW_H));
        row.button = true;
        if let Some(sprite) = switch_icon(key) {
            let mut icon = picture("Icon", sprite);
            place(&mut icon, vec2(0.0, 0.5), vec2(0.5, 0.5), vec2(115.0, 0.0), vec2(140.0, 140.0));
            row.children.push(icon);
        }
        let mut name = text(body, "Label", &crate::lang::ours(label), 1, 60.0, 40.0, false);
        place(&mut name, vec2(0.0, 0.5), vec2(0.0, 0.5), vec2(240.0, 0.0), vec2(ROW_W - 640.0, 150.0));
        row.children.push(name);
        let mut toggle = Node::from_json(&serde_json::json!({"name":"Toggle","active":true}));
        place(&mut toggle, vec2(1.0, 0.5), vec2(1.0, 0.5), vec2(-50.0, 0.0), vec2(330.0, 150.0));
        toggle.children = vec![panel("Bg", vec2(250.0, 85.0), WHITE, "SmallSquareWhite"), panel("Knob", vec2(150.0, 150.0), WHITE, "BlueBtnCircleSmall")];
        paint_switch(&mut toggle, choices[i]);
        row.children.push(toggle);
        rows.children.push(row);
    }
    out.push(rows);
    out
}

impl WelcomePopup {
    pub fn load(prefabs: &Path) -> Self {
        // The account screen's input box (as the profile card's name field) and its text.
        let link = Node::load(&prefabs.join("LinkAccountUI.json"));
        let base = "Canvas/LinkAccountScreen/Login/AnimatedObject";
        let field = link.as_ref().and_then(|l| Some((l.find(&format!("{base}/EmailBox"))?.clone(), l.find(&format!("{base}/EmailTxtField"))?.clone())));
        Self::build(Node::load(&prefabs.join("CommonPopup.json")), Carousel::load(prefabs), field)
    }

    fn build(node: Option<Node>, carousel: Carousel, field: Option<(Node, Node)>) -> Self {
        let mut body = None;
        let node = node.map(|mut n| {
            for p in ["Buttons/ConfirmButton/CashInfo", "CashInfo", "UserId", "GameVersion", "Cross", "Tick", "Spinner"] {
                n.set_active(&format!("{LAYOUT}/{p}"), false);
            }
            n.hide_named(&["Jewel"]);
            if let Some(b) = n.find_mut(&format!("{LAYOUT}/Body")).and_then(|b| b.txt.as_mut()) {
                b.size = 64.0;
            }
            body = n.find(&format!("{LAYOUT}/Body")).cloned();
            // The card: an inset panel, the arrows either side and the pips under it, between
            // the body (notes only) and the buttons.
            if let Some(layout) = n.find_mut(LAYOUT) {
                let mut card = Node::from_json(&serde_json::json!({"name":"Card","active":false}));
                card.rt.size = vec2(WELCOME_W, CARD_H);
                // (One colour: the card sits on the popup's own panel, no darker inset.)
                let mut inset = panel("Panel", vec2(PANEL_W, PANEL_H), Color::new(1.0, 1.0, 1.0, 0.0), "BlueInsertPanelRound");
                place(&mut inset, vec2(0.5, 1.0), vec2(0.5, 1.0), Vec2::ZERO, vec2(PANEL_W, PANEL_H));
                card.children.push(inset);
                for (next, name, x) in [(false, "ArrowPrev", -ARROW_X), (true, "ArrowNext", ARROW_X)] {
                    card.children.push(carousel.arrow(next, name, vec2(0.5, 1.0), vec2(x, -PANEL_H / 2.0), 150.0, vec2(220.0, 420.0)));
                }
                let mut pips = carousel.pips("PagePips", PAGES.len(), 0);
                place(&mut pips, vec2(0.5, 0.0), vec2(0.5, 0.0), vec2(0.0, 30.0), vec2(600.0, 64.0));
                pips.rt.scale = vec2(1.3, 1.3);
                card.children.push(pips);
                let at = layout.children.iter().position(|c| c.name == "Body").map_or(layout.children.len(), |i| i + 1);
                layout.children.insert(at, card);
            }
            n
        });
        // The box with its text inside (the body's look when the prefab isn't there).
        let (mut field, text_style) = field.unwrap_or_else(|| (panel("NameBox", vec2(1228.9, 122.2), WHITE, "BlueInsertPanelRound"), body.clone().unwrap_or_else(|| Node::from_json(&serde_json::json!({"name":"Text","active":true})))));
        field.children.retain(|c| c.name != "Text");
        let mut t = text_style;
        t.name = "Text".into();
        t.active = true;
        t.rt.amin = Vec2::ZERO;
        t.rt.amax = Vec2::ONE;
        t.rt.pivot = vec2(0.5, 0.5);
        t.rt.pos = Vec2::ZERO;
        t.rt.size = vec2(-80.0, -30.0);
        t.rt.scale = Vec2::ONE;
        if let Some(x) = &mut t.txt {
            x.text.clear();
            x.h = 2;
            x.v = 512;
            x.size = 80.0;
            x.max = 80.0;
            x.min = 48.0;
            x.auto = true;
            x.wrap = false;
            x.color = WHITE;
        }
        field.children.push(t);
        let mut w = Self { node, body, field, name: String::new(), name_error: false, opened_at: None, decided: false, other: false, page: 0, choices: [true; CHOICES.len()] };
        w.layout_page();
        w
    }

    /// The popup's width: wide for the welcome's cards, the prefab's own for notes.
    fn set_mode(n: &mut Node, welcome: bool) {
        let w = if welcome { WELCOME_W } else { NOTE_W };
        if let Some(l) = n.find_mut(LAYOUT) {
            l.rt.size.x = w;
        }
        if let Some(b) = n.find_mut(&format!("{LAYOUT}/Banner")) {
            b.rt.size.x = w + 100.0;
        }
        n.set_active(&format!("{LAYOUT}/Body"), !welcome);
        n.set_active(CARD, welcome);
        // (The welcome's cards carry their own plain title; notes keep the ribbon.)
        n.set_active(&format!("{LAYOUT}/Banner"), !welcome);
    }

    /// Texts, card, arrows, pips and buttons for the current page.
    fn layout_page(&mut self) {
        let (page, choices) = (self.page, self.choices);
        let Some(n) = self.node.as_mut() else { return };
        let (title, _, confirm) = PAGES[page];
        Self::set_mode(n, true);
        n.set_text(&format!("{LAYOUT}/Banner/Title"), &crate::lang::ours(title));
        n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), &crate::lang::ours(confirm));
        // (The arrows move between cards; the one button only finishes, on the last.)
        n.set_active(&format!("{LAYOUT}/Buttons/ConfirmButton"), page + 1 == PAGES.len());
        // (The arrows go back; the one button goes on.)
        n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), false);
        n.set_active(PREV, page > 0);
        n.set_active(NEXT, page + 1 < PAGES.len());
        for i in 0..PAGES.len() {
            n.set_active(&format!("{PIPS}/Pip{i}/On"), i == page);
        }
        if let (Some(inset), Some(body)) = (n.find_mut(PANEL), self.body.as_ref()) {
            inset.children = card_contents(body, &self.field, page, &choices);
        }
        self.paint_name(false);
    }

    /// The name field's text (with the caret) and the hint under it.
    fn paint_name(&mut self, caret: bool) {
        let (name, error) = (self.name.clone(), self.name_error);
        let Some(n) = self.node.as_mut() else { return };
        n.set_text(&format!("{NAME_BOX}/Text"), &format!("{name}{}", if caret { "|" } else { "" }));
        // (Only a problem is spelled out: the card stays uncluttered.)
        n.set_text(NAME_HINT, &if error { crate::lang::ours("Enter a name of 1 to 24 characters.") } else { String::new() });
        n.set_text_color(NAME_HINT, if error { Color::from_rgba(255, 176, 92, 255) } else { Color::from_rgba(212, 230, 250, 255) });
    }

    /// The name as typed is one the profile takes (local_profile::rename's rule: 1 to 24
    /// characters once trimmed, no control characters; rename checks it again when saving).
    fn name_ok(&self) -> bool {
        let name = self.name.trim();
        !name.is_empty() && name.chars().count() <= NAME_MAX && !name.chars().any(char::is_control)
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
            self.name = crate::local_profile::get(root).name.chars().take(NAME_MAX).collect();
            self.name_error = false;
            self.paint_name(false);
            // RRBTD6_WELCOME_PAGE=n: open on card n (screenshots of each card).
            if let Some(p) = std::env::var("RRBTD6_WELCOME_PAGE").ok().and_then(|v| v.parse::<usize>().ok()).filter(|&p| p < PAGES.len()) {
                self.page = p;
                self.layout_page();
            }
        }
    }

    /// The same popup for other one-button notes (a co-op player's profile).
    pub fn show(&mut self, title: &str, body: &str) {
        if let Some(n) = self.node.as_mut() {
            Self::set_mode(n, false);
            n.set_text(&format!("{LAYOUT}/Banner/Title"), &crate::lang::ours(title));
            n.set_text(&format!("{LAYOUT}/Body"), body);
            n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), "OK");
        n.set_active(&format!("{LAYOUT}/Buttons/ConfirmButton"), true);
            n.set_active(&format!("{LAYOUT}/Buttons/CancelButton"), false);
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
        // The name card's name, when it's one the profile takes and a change.
        if self.name_ok() && crate::local_profile::get(root).name != self.name.trim() && crate::local_profile::rename(root, &self.name).is_ok() {
            crate::frontend::account_preview::refresh_local(root);
        }
    }

    pub fn is_open(&self) -> bool {
        self.opened_at.is_some() && self.node.is_some()
    }

    /// Goes to card `page` (a pip, an arrow, Next); not on from the name card without a name.
    fn go(&mut self, page: usize) {
        if self.page == 0 && page > 0 && !self.name_ok() {
            self.name_error = true;
            self.paint_name(false);
            return;
        }
        self.name_error = false;
        if page < PAGES.len() && page != self.page {
            self.page = page;
            self.layout_page();
        }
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
        if ready && self.page == 0 {
            // The name field: typing, Backspace (repeating while held), Ctrl+V.
            let mut changed = false;
            let ctrl = crate::text_input::command_down();
            while let Some(c) = get_char_pressed() {
                if !ctrl && !c.is_control() && self.name.chars().count() < NAME_MAX {
                    self.name.push(c);
                    changed = true;
                }
            }
            if ctrl && is_key_pressed(KeyCode::V) {
                let pasted = macroquad::miniquad::window::clipboard_get().unwrap_or_default();
                for c in pasted.chars().filter(|c| !c.is_control()) {
                    if self.name.chars().count() < NAME_MAX {
                        self.name.push(c);
                        changed = true;
                    }
                }
            }
            if crate::text_input::backspace_repeat() {
                changed |= self.name.pop().is_some();
            }
            if changed {
                self.name_error = false;
            }
            self.paint_name((get_time() * 2.0) as i64 % 2 == 0);
        }
        let Some(n) = self.node.as_ref() else { return false };
        let toggled = if ready && last {
            CHOICES.iter().position(|(key, _)| n.clicked(&format!("{SWITCHES}/sw_{key}")))
        } else {
            None
        };
        let prev = ready && self.page > 0 && (n.clicked(PREV) || is_key_pressed(KeyCode::Left));
        let next = ready && !last && (n.clicked(NEXT) || is_key_pressed(KeyCode::Right));
        let pip = if ready { (0..PAGES.len()).find(|i| n.clicked(&format!("{PIPS}/Pip{i}"))) } else { None };
        // (It can't be closed early: only Let's Go! on the last card finishes it.)
        let _ = escape;
        let finished = confirm && last;
        if let Some(i) = toggled {
            self.choices[i] = !self.choices[i];
            self.layout_page();
        } else if prev {
            self.go(self.page - 1);
        } else if next || (confirm && !last) {
            self.go(self.page + 1);
        } else if let Some(i) = pip {
            self.go(i);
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
    // (In one step, as every other settings save: a write cut short keeps the old file.)
    let _ = crate::settings_recovery::write(&path, &v);
}

/// A node's rect in its parent's (min corner + size, y up), as uitree lays out anchored nodes.
#[cfg(test)]
pub(crate) fn local_rect(n: &Node, parent: Vec2) -> Rect {
    let (amin, amax) = (parent * n.rt.amin, parent * n.rt.amax);
    let size = amax - amin + n.rt.size;
    let pivot = amin + (amax - amin) * n.rt.pivot + n.rt.pos;
    let min = pivot - size * n.rt.pivot;
    Rect::new(min.x, min.y, size.x, size.y)
}

#[cfg(test)]
pub(crate) fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w - 0.01 && b.x < a.x + a.w - 0.01 && a.y < b.y + b.h - 0.01 && b.y < a.y + a.h - 0.01
}

#[cfg(test)]
pub(crate) fn inside(a: Rect, outer: Rect) -> bool {
    a.x >= outer.x - 0.01 && a.y >= outer.y - 0.01 && a.x + a.w <= outer.x + outer.w + 0.01 && a.y + a.h <= outer.y + outer.h + 0.01
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_is_translated() {
        let has = |s: &str| crate::lang_ours::OURS.iter().any(|(e, _)| *e == s);
        let texts = PAGES.iter().flat_map(|(t, w, c)| [*t, *w, *c])
            .chain(ROWS.iter().flat_map(|r| r.iter().map(|(_, l)| *l)))
            .chain(CHOICES.iter().map(|(_, l)| *l));
        for t in texts {
            assert!(has(t), "{t:?} is not in lang_ours.rs");
        }
    }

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

    #[test]
    fn welcome_choices_are_saved_in_one_step() {
        let root = crate::save_file::tests::folder("welcome");
        std::fs::write(root.join("settings.json"), r#"{"hero":"Quincy"}"#).unwrap();
        // A save cut short earlier left a half-written temporary file: it is replaced, not read.
        std::fs::write(root.join("settings.json.tmp"), b"{\"her").unwrap();
        save_choices(&root, &[true, false, false]);
        let v = crate::read_settings(&root);
        assert_eq!((v["hero"].as_str(), v[SEEN].as_bool()), (Some("Quincy"), Some(true)));
        assert!(!root.join("settings.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// CommonPopup's layout as far as the welcome uses it.
    fn popup() -> WelcomePopup {
        let text = |name: &str| serde_json::json!({"name":name,"active":true,"comps":[{"type":"TextMeshProUGUI","enabled":true,"m_text":"","m_fontSize":36}]});
        let node = Node::from_json(&serde_json::json!({"name":"CommonPopup","active":true,"children":[{"name":"AnimatedObject","active":true,"children":[
            {"name":"Layout","active":true,"rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pivot":[0.5,0.5],"size":[2100,0],"scale":[1,1]},"children":[
                {"name":"Banner","active":true,"rect":{"size":[2200,226]},"children":[text("Title")]},
                text("Body"),
                {"name":"Buttons","active":true,"children":[
                    {"name":"CancelButton","active":true,"children":[text("CancelText")]},
                    {"name":"ConfirmButton","active":true,"children":[text("ConfirmText")]}]}]}]}]}));
        WelcomePopup::build(Some(node), Carousel::built(), None)
    }

    #[test]
    fn carousel_arrows_and_pips_follow_the_card() {
        let mut w = popup();
        w.name = "Player".into();
        let last = PAGES.len() - 1;
        for page in [0, 1, 2, 3, 2, 1, 0] {
            w.go(page);
            assert_eq!(w.page, page);
            let n = w.node.as_ref().unwrap();
            assert_eq!(n.find(PREV).unwrap().active, page > 0, "page {page}");
            assert_eq!(n.find(NEXT).unwrap().active, page < last, "page {page}");
            let pips = n.find(PIPS).unwrap();
            assert_eq!(pips.children.len(), PAGES.len());
            for (i, pip) in pips.children.iter().enumerate() {
                assert_eq!(pip.find("On").unwrap().active, i == page, "page {page} pip {i}");
                assert_eq!(pip.img.as_ref().unwrap().sprite.as_deref(), Some("PagePipOff"));
            }
            assert_eq!(n.find(SWITCHES).is_some(), page == last);
            assert_eq!(n.find(NAME_BOX).is_some(), page == 0);
            assert!(n.find(&format!("{PANEL}/Art0")).is_none());
            assert_eq!(n.find(&format!("{PANEL}/Diff0")).is_some(), page == 1 || page == 2);
            assert_eq!(n.find(&format!("{LAYOUT}/Buttons/ConfirmButton")).unwrap().active, page == last);
            assert_eq!(n.find(&format!("{PANEL}/Title")).unwrap().txt.as_ref().unwrap().text, PAGES[page].0);
            assert!(!n.find(&format!("{LAYOUT}/Banner")).unwrap().active);
            // The welcome uses the card, not the note's Body, and no Back button.
            assert!(n.find(CARD).unwrap().active && !n.find(&format!("{LAYOUT}/Body")).unwrap().active);
            assert!(!n.find(&format!("{LAYOUT}/Buttons/CancelButton")).unwrap().active);
        }
        // A note: the prefab's width and Body, no card.
        let n = w.node.as_mut().unwrap();
        WelcomePopup::set_mode(n, false);
        assert!(!n.find(CARD).unwrap().active && n.find(&format!("{LAYOUT}/Body")).unwrap().active);
        assert_eq!(n.find(LAYOUT).unwrap().rt.size.x, NOTE_W);
    }

    #[test]
    fn the_name_card_needs_a_valid_name_to_go_on() {
        let mut w = popup();
        for bad in ["", "   ", "abcdefghijklmnopqrstuvwxy"] {
            w.name = bad.into();
            w.go(1);
            assert_eq!(w.page, 0, "{bad:?}");
            let hint = w.node.as_ref().unwrap().find(NAME_HINT).unwrap().txt.as_ref().unwrap().text.clone();
            assert!(hint.contains("1 to 24"), "{hint}");
        }
        w.name = "Monkey Fan".into();
        w.paint_name(true);
        assert_eq!(w.node.as_ref().unwrap().find(&format!("{NAME_BOX}/Text")).unwrap().txt.as_ref().unwrap().text, "Monkey Fan|");
        w.go(3);
        assert_eq!(w.page, 3);
        // The field, the question and the hint sit apart inside the card.
        w.go(0);
        let n = w.node.as_ref().unwrap();
        let panel_rect = Rect::new(0.0, 0.0, PANEL_W, PANEL_H);
        let parts: Vec<Rect> = ["Text", "NameBox", "Hint"].iter().map(|p| local_rect(n.find(&format!("{PANEL}/{p}")).unwrap(), panel_rect.size())).collect();
        for (a, pa) in parts.iter().enumerate() {
            assert!(inside(*pa, panel_rect), "{a}");
            for pb in &parts[a + 1..] {
                assert!(!overlaps(*pa, *pb));
            }
        }
    }

    #[test]
    fn switch_rows_have_icons_and_do_not_overlap() {
        let mut w = popup();
        w.name = "Player".into();
        w.choices = [true, false, true];
        let last = PAGES.len() - 1;
        w.go(last);
        let n = w.node.as_ref().unwrap();
        let panel_rect = Rect::new(0.0, 0.0, PANEL_W, PANEL_H);
        let rows = n.find(SWITCHES).unwrap();
        let rows_rect = local_rect(rows, panel_rect.size());
        assert!(inside(rows_rect, panel_rect));
        let intro = local_rect(n.find(&format!("{PANEL}/Text")).unwrap(), panel_rect.size());
        assert!(inside(intro, panel_rect) && !overlaps(intro, rows_rect));
        let mut seen = Vec::new();
        for (i, (key, _)) in CHOICES.iter().enumerate() {
            let row = rows.find(&format!("sw_{key}")).unwrap();
            let r = local_rect(row, rows_rect.size());
            assert!(inside(r, Rect::new(0.0, 0.0, rows_rect.w, rows_rect.h)), "{key}");
            assert!(seen.iter().all(|s| !overlaps(*s, r)), "{key}");
            seen.push(r);
            let parts: Vec<Rect> = ["Icon", "Label", "Toggle"].iter().map(|p| local_rect(row.find(p).unwrap(), r.size())).collect();
            for (a, pa) in parts.iter().enumerate() {
                assert!(inside(*pa, Rect::new(0.0, 0.0, r.w, r.h)), "{key} part {a}");
                for pb in &parts[a + 1..] {
                    assert!(!overlaps(*pa, *pb), "{key}");
                }
            }
            assert_eq!(row.find("Icon").unwrap().img.as_ref().unwrap().sprite.as_deref(), switch_icon(key));
            let knob = row.find("Toggle/Knob").unwrap().rt.pos.x;
            assert_eq!(knob > 0.0, w.choices[i]);
        }
        // The pictures and text of the info cards stay inside the card, apart.
        for page in 1..last {
            let mut w = popup();
            w.name = "Player".into();
            w.go(page);
            let n = w.node.as_ref().unwrap();
            let text = local_rect(n.find(&format!("{PANEL}/Text")).unwrap(), panel_rect.size());
            assert!(inside(text, panel_rect));
            for (i, _) in ART[page].iter().enumerate() {
                let art = local_rect(n.find(&format!("{PANEL}/Art{i}")).unwrap(), panel_rect.size());
                assert!(inside(art, panel_rect) && !overlaps(art, text), "page {page} art {i}");
            }
            let mut rows: Vec<Rect> = vec![text];
            for (i, _) in ROWS[page].iter().enumerate() {
                let row = n.find(&format!("{PANEL}/Diff{i}")).unwrap();
                let r = local_rect(row, panel_rect.size());
                assert!(inside(r, panel_rect) && rows.iter().all(|o| !overlaps(*o, r)), "diff {i}");
                rows.push(r);
                let icon = local_rect(row.find("Icon").unwrap(), r.size());
                let line = local_rect(row.find("Line").unwrap(), r.size());
                assert!(!overlaps(icon, line), "diff {i}");
            }
        }
        // The arrows sit beside the card, inside the popup; the pips under it.
        let card = Rect::new(0.0, 0.0, WELCOME_W, CARD_H);
        let inset = local_rect(n.find(PANEL).unwrap(), card.size());
        for p in [PREV, NEXT] {
            let mut w = popup();
            w.name = "Player".into();
            w.go(1);
            let a = local_rect(w.node.as_ref().unwrap().find(p).unwrap(), card.size());
            assert!(inside(a, card) && !overlaps(a, inset), "{p}");
        }
        let pips = n.find(PIPS).unwrap();
        let mut pr = local_rect(pips, card.size());
        pr.h *= pips.rt.scale.y;
        assert!(inside(pr, card) && !overlaps(pr, inset));
    }

    #[test]
    fn carousel_controls_come_from_the_featured_banner() {
        let prefabs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/ui/prefabs");
        if !prefabs.join("GameEventsUI.json").exists() {
            return;
        }
        let c = Carousel::load(&prefabs);
        assert_eq!(c.next.find("Image").unwrap().img.as_ref().unwrap().sprite.as_deref(), Some("NextArrowSmallYellow"));
        assert_eq!(c.prev.find("Image").unwrap().rt.scale.x, -1.0);
        let pip = &c.pips.children[0];
        assert_eq!(pip.img.as_ref().unwrap().sprite.as_deref(), Some("PagePipOff"));
        assert_eq!(pip.find("On").unwrap().img.as_ref().unwrap().sprite.as_deref(), Some("PagePipOn"));
        let pips = c.pips("P", 4, 2);
        assert_eq!(pips.children.iter().filter(|p| p.find("On").unwrap().active).count(), 1);
        assert!(pips.find("Pip2/On").unwrap().active);
    }
}

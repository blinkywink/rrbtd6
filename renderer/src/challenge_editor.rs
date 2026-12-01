//! The co-op host's Custom match rules, edited in the game's own Challenge Editor scene
//! (ChallengeEditor.unity): start rules (cash, lives, max lives, start and end round), the special
//! condition, the seven sliders, the modifiers (ChallengeModifierSettings), the towers available
//! with their counts (TowerSelect) and each tower's path limits (TowerRestrictions). The map,
//! difficulty and mode are the lobby's (shown, not edited here); no name, Random or Undo (a room
//! has no saved challenges). Ranges are the editor's (rrbtd6_coop::Challenge::valid). Not in BTD6
//! as a co-op lobby feature (DEVIATIONS.md).

use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use rrbtd6_coop::{Challenge, ChallengeTower, REMOVABLE_DISABLED};
use std::path::Path;

const ROOT: &str = "Canvas/ChallengeEditor";
const MAIN: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything";
const RULES: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/TopArea/GameModeRules";
const SLIDERS: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/CollapsibleArea/ChallengeSliderSettings/Sliders";
const MODS: &str = "Canvas/ChallengeEditor/ChallengeModifierSettings";
const SELECT: &str = "Canvas/ChallengeEditor/TowerSelect";
const RESTRICT: &str = "Canvas/ChallengeEditor/TowerRestrictions";
/// The special condition's amount (beside its dropdown, in its own group).
const SPECIAL_INPUT: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/TopArea/GameModeRules/SpecialConditionInputGroup/SpecialConditionInput";
/// The scrolled content and the strip of available towers on the main screen.
const CONTENT: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content";
const VIEWPORT: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport";
const STRIP: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/CollapsibleArea/Towers/TowerScrollRect/TowerContainer/TowerContent";
/// An empty rules field: the game's own value (the map's, the mode's).
const DEFAULT_TEXT: &str = "Default";
/// The towers grid on the restrictions screen.
const RESTRICT_GRID: &str = "Canvas/ChallengeEditor/TowerRestrictions/ScrollRect/Content/IncludedTowers";
const MODIFIERS_HINT: &str = "Click a modifier to move it between Excluded and Included.";

/// The editor's sliders: panel name and its (min, max) in percent (server editor settings).
const SLIDER_RANGES: [(&str, u32, u32); 7] = [
    ("BloonSpeedSlider", 5, 500),
    ("MoabSpeedSlider", 5, 500),
    ("CeramicHealthSlider", 10, 2000),
    ("MoabHealthSlider", 5, 2000),
    ("RegrowSlider", 5, 1500),
    ("CooldownReductionSlider", 5, 500),
    ("RemoveableCostSlider", 0, REMOVABLE_DISABLED),
];
/// The modifier toggles (ModifierSettingsButton) the clone has: node name, its label.
const MODIFIERS: [(&str, &str); 6] = [
    ("MKToggle", "No Monkey Knowledge"),
    ("SellingToggle", "No Selling"),
    ("CamoToggle", "All Camo"),
    ("ContinueToggle", "No Continues"),
    ("RegenToggle", "All Regrow"),
    ("PowersToggle", "No Powers"),
];
/// The start-rule inputs: node, character limit.
const INPUTS: [(&str, usize); 5] = [("StartingCashInput", 7), ("StartingLivesInput", 7), ("MaxLivesInput", 7), ("StartRoundInput", 4), ("EndRoundInput", 4)];
const SPECIAL: [&str; 3] = ["None", "Least Cash", "Least Tiers"];

#[derive(Clone, Copy, PartialEq)]
enum Sub {
    Main,
    Modifiers,
    Towers,
    Restrictions,
}

/// What closing the editor did.
pub enum Closed {
    /// Done: use these rules.
    Done(Challenge),
    /// Back without changes.
    Cancel,
}

pub struct ChallengeEditor {
    node: Option<Node>,
    open: bool,
    sub: Sub,
    rules: Challenge,
    /// The input being typed in (index into INPUTS, or 5: the special condition's) and its text.
    focus: Option<(usize, String)>,
    /// A slider being dragged.
    drag: Option<usize>,
    /// Every tower and hero the shop has: (id, icon, hero).
    towers: Vec<(String, Option<String>, bool)>,
    /// The tower whose paths TowerRestrictions shows.
    restricting: usize,
    loc: std::collections::HashMap<String, String>,
    /// A guest's look at the room's rules: nothing changes, Done is Close.
    view: Option<Challenge>,
    /// The main screen's scroll (content units down), and the towers strip's tile.
    scroll: f32,
    strip_tile: Option<Node>,
}

fn slider_get(c: &Challenge, i: usize) -> u32 {
    [c.bloon_speed, c.moab_speed, c.bloon_health, c.moab_health, c.regrow_rate, c.ability_cooldown, c.removable_cost][i]
}
fn slider_set(c: &mut Challenge, i: usize, v: u32) {
    let (_, lo, hi) = SLIDER_RANGES[i];
    let v = v.clamp(lo, hi);
    *[&mut c.bloon_speed, &mut c.moab_speed, &mut c.bloon_health, &mut c.moab_health, &mut c.regrow_rate, &mut c.ability_cooldown, &mut c.removable_cost][i] = v;
}
fn modifier(c: &mut Challenge, i: usize) -> &mut bool {
    [&mut c.disable_mk, &mut c.disable_selling, &mut c.all_camo, &mut c.no_continues, &mut c.all_regen, &mut c.disable_powers][i]
}
fn input_get(c: &Challenge, i: usize) -> i64 {
    [c.cash, c.lives, c.max_lives, c.start_round as i64, c.end_round as i64, c.special_amount][i]
}
/// The editor's text-field rules: empty is -1 (not set); 0 or below -1 is -1 (cash: only
/// below -1); max lives at least lives; end round at least start round; caps 9,999,999 / 300.
fn input_set(c: &mut Challenge, i: usize, text: &str) {
    let v: i64 = text.trim().parse().unwrap_or(-1);
    let v = if (i == 0 && v < -1) || (i != 0 && v < 1) { -1 } else { v };
    match i {
        0 => c.cash = v.min(9_999_999),
        1 => c.lives = v.min(9_999_999),
        2 => c.max_lives = v.min(9_999_999),
        3 => c.start_round = v.min(300) as i32,
        4 => c.end_round = v.min(300) as i32,
        _ => c.special_amount = v.min(99_999_999),
    }
    if c.max_lives > 0 && c.lives > 0 && c.max_lives < c.lives {
        c.max_lives = c.lives;
    }
    if c.end_round > 0 && c.start_round > 0 && c.end_round < c.start_round {
        c.end_round = c.start_round;
    }
}
/// A slider's shown value: whole percent; the removable cost's ends are "Free" / "Disabled".
fn slider_text(i: usize, v: u32) -> String {
    if i == 6 && v == 0 {
        "Free".into()
    } else if i == 6 && v >= REMOVABLE_DISABLED {
        "Disabled".into()
    } else {
        format!("{v}%")
    }
}

impl ChallengeEditor {
    pub fn load(root: &Path, loc: std::collections::HashMap<String, String>) -> Self {
        let node = crate::menus::scene(&root.join("ui/prefabs/ChallengeEditor.json")).map(|mut n| {
            // No saved challenges or map choice here: the lobby has the map.
            for p in ["TopArea/Title", "TopArea/RandomBtn", "TopArea/UndoChangesBtn", "TopArea/MapSelect",
                      "TopArea/GameModeRules/SpecialConditionInputGroup/SpecialConditionAutoToggle",
                      "TopArea/GameModeRules/SpecialConditionInputGroup/SpecialConditionAutoLabel",
                      "TopArea/GameModeRules/DifficultyDropdown/Arrow", "TopArea/GameModeRules/GameModeDropdown/Arrow"] {
                n.set_active(&format!("{MAIN}/{p}"), false);
            }
            for p in ["ChallengeMapSelect", "MapSelect", "TopInfo/Panel"] {
                n.set_active(&format!("{ROOT}/{p}"), false);
            }
            // Double Cash and Fast Track don't exist in the clone.
            for p in ["DoubleCashToggle", "FastTrackToggle"] {
                n.set_active(&format!("{MODS}/Content/ScrollRect/Content/ExcludedSlots/{p}"), false);
            }
            n.set_active(&format!("{ROOT}/Play"), true);
            n.set_text(&format!("{ROOT}/Play/PlayBtn/Label"), "Done");
            n.set_text(&format!("{ROOT}/TopInfo/Title"), "Custom Rules");
            // Done left of Reset, not under it (the prefab's Play sits 87 units into Reset).
            if let Some(play) = n.find_mut(&format!("{ROOT}/Play")) {
                play.rt.pos.x = 934.0;
            }
            // The rules centred where the map select was (the map is the lobby's): their labels
            // start 1220 left of the group's centre, the round inputs end 1180 right of it.
            if let Some(rules) = n.find_mut(RULES) {
                rules.rt.pos.x -= 635.0;
            }
            // The modifiers' info panel: what to do (a hovered modifier's name over it).
            n.set_text(&format!("{MODS}/Content/InfoPanel/Title"), "Modifiers");
            n.set_text(&format!("{MODS}/Content/InfoPanel/Description"), MODIFIERS_HINT);
            n
        });
        let mut node = node;
        // The towers strip's tile; the strip lists the towers available (filled in bind).
        let strip_tile = node.as_mut().and_then(|n| n.find_mut(STRIP)).and_then(|s| std::mem::take(&mut s.children).into_iter().next());
        Self { node, open: false, sub: Sub::Main, rules: Challenge::default(), focus: None, drag: None, towers: Vec::new(), restricting: 0, loc, view: None, scroll: 0.0, strip_tile }
    }

    pub fn available(&self) -> bool {
        self.node.is_some()
    }
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens on `rules` (a room's, or the defaults), with the lobby's difficulty and mode names
    /// shown and every tower the shop has.
    pub fn open(&mut self, rules: Challenge, view_only: bool, difficulty: &str, mode: &str, towers: Vec<(String, Option<String>, bool)>) {
        self.view = view_only.then(|| rules.clone());
        self.rules = rules;
        // (A shop entry without an icon: its MonkeyIcons sprite by id.)
        self.towers = towers.into_iter().map(|(id, icon, hero)| { let icon = icon.or_else(|| Some(format!("{id}Icon"))); (id, icon, hero) }).collect();
        // Heroes have no upgrade paths: the restrictions open on the first tower.
        self.restricting = self.towers.iter().position(|t| !t.2).unwrap_or(0);
        self.open = true;
        self.sub = Sub::Main;
        // Autotest: RRBTD6_CHALLENGE_SUB=modifiers|towers|restrictions opens on that screen.
        if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
            self.sub = match std::env::var("RRBTD6_CHALLENGE_SUB").as_deref() {
                Ok("modifiers") => Sub::Modifiers,
                Ok("towers") => Sub::Towers,
                Ok("restrictions") => Sub::Restrictions,
                _ => Sub::Main,
            };
        }
        self.focus = None;
        self.drag = None;
        self.scroll = if std::env::var_os("RRBTD6_AUTOTEST").is_some() { std::env::var("RRBTD6_CHALLENGE_SCROLL").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0) } else { 0.0 };
        if let Some(n) = self.node.as_mut() {
            n.set_text(&format!("{RULES}/DifficultyDropdown/Text"), difficulty);
            n.set_text(&format!("{RULES}/GameModeDropdown/Text"), mode);
            n.set_interactable(&format!("{RULES}/DifficultyDropdown"), false);
            n.set_interactable(&format!("{RULES}/GameModeDropdown"), false);
            n.set_text(&format!("{ROOT}/Play/PlayBtn/Label"), if view_only { "Close" } else { "Done" });
            n.set_active(&format!("{ROOT}/Reset"), !view_only);
        }
    }

    fn name(&self, id: &str) -> String {
        self.loc.get(id).cloned().unwrap_or_else(|| crate::spaced(id))
    }

    /// The towers' current rules: listed ones (empty list: every tower, any number).
    fn included(&self) -> Vec<usize> {
        (0..self.towers.len()).filter(|&i| self.rules.towers.is_empty() || self.rules.towers.iter().any(|t| t.tower == self.towers[i].0)).collect()
    }
    fn entry(&mut self, i: usize) -> &mut ChallengeTower {
        // (The first edit of "every tower" lists them all, any number.)
        if self.rules.towers.is_empty() {
            self.rules.towers = self.towers.iter().map(|t| ChallengeTower { tower: t.0.clone(), max: -1, blocked: [0; 3] }).collect();
        }
        let id = self.towers[i].0.clone();
        if !self.rules.towers.iter().any(|t| t.tower == id) {
            self.rules.towers.push(ChallengeTower { tower: id.clone(), max: -1, blocked: [0; 3] });
        }
        self.rules.towers.iter_mut().find(|t| t.tower == id).unwrap()
    }

    /// The tiles of the towers in `group` (Included / Excluded grids), from the TowerPrefab.
    fn tiles(&self, n: &Node, include: bool) -> Vec<Node> {
        let Some(proto) = n.find(&format!("{ROOT}/TowerPrefab")).cloned() else { return Vec::new() };
        let inc = self.included();
        (0..self.towers.len()).filter(|i| inc.contains(i) == include).map(|i| {
            let (id, icon, _) = &self.towers[i];
            let mut t = proto.clone();
            t.name = format!("T{i}");
            t.active = true;
            t.set_sprite("Icon", icon.as_deref());
            let max = self.rules.towers.iter().find(|x| &x.tower == id).map_or(-1, |x| x.max);
            // (The count badge shows a limit; no badge: any number.)
            t.set_active("TowerCountIcon", include && max >= 0);
            t.set_text("TowerCountIcon/Text", &max.max(0).to_string());
            t.set_active("PlusBtn", include);
            t.set_active("MinusBtn", include);
            t.set_active("ExcludedIcon", !include);
            let b = self.rules.towers.iter().find(|x| &x.tower == id).map_or([0; 3], |x| x.blocked);
            t.set_text("PathNumber", &format!("{}-{}-{}", 5 - b[0], 5 - b[1], 5 - b[2]));
            t
        }).collect()
    }

    fn bind(&mut self) {
        let rules = self.rules.clone();
        let focus = self.focus.clone();
        let sub = self.sub;
        let inc = self.included();
        let restricting = self.restricting;
        let tiles = self.node.as_ref().map(|n| (self.tiles(n, true), self.tiles(n, false))).unwrap_or_default();
        let restrict_name = self.towers.get(restricting).map(|t| self.name(&t.0)).unwrap_or_default();
        let restrict_id = self.towers.get(restricting).map(|t| t.0.clone()).unwrap_or_default();
        // The restrictions screen's towers (no heroes): the one shown is selected.
        let restrict_tiles: Vec<Node> = self.node.as_ref().and_then(|n| n.find(&format!("{RESTRICT}/TowerPrefab")).cloned()).map(|proto| inc.iter().filter(|&&i| !self.towers[i].2).map(|&i| {
            let (id, icon, _) = &self.towers[i];
            let mut t = proto.clone();
            t.name = format!("R{i}");
            t.active = true;
            t.set_sprite("Icon", icon.as_deref());
            t.set_active("Selected", i == restricting);
            let b = rules.towers.iter().find(|x| &x.tower == id).map_or([0; 3], |x| x.blocked);
            t.set_text("PathNumber", &format!("{}-{}-{}", 5 - b[0], 5 - b[1], 5 - b[2]));
            t
        }).collect()).unwrap_or_default();
        // The main screen's strip: each tower available, with its count limit and paths.
        let strip: Vec<Node> = self.strip_tile.as_ref().map(|proto| inc.iter().map(|&i| {
            let (id, icon, _) = &self.towers[i];
            let mut t = proto.clone();
            t.name = format!("S{i}");
            t.active = true;
            t.set_sprite("Icon", icon.as_deref());
            t.set_active("ExcludedIcon", false);
            t.set_active("TowerCountIcon", false);
            let b = rules.towers.iter().find(|x| &x.tower == id).map_or([0; 3], |x| x.blocked);
            t.set_text("PathNumber", &format!("{}-{}-{}", 5 - b[0], 5 - b[1], 5 - b[2]));
            t
        }).collect()).unwrap_or_default();
        let Some(n) = self.node.as_mut() else { return };
        if let Some(s) = n.find_mut(STRIP) {
            s.children = strip;
        }
        for (i, (input, _)) in INPUTS.iter().enumerate() {
            let shown = match &focus {
                Some((f, text)) if *f == i => format!("{text}|"),
                _ => { let v = input_get(&rules, i); if v < 0 { DEFAULT_TEXT.to_owned() } else { v.to_string() } }
            };
            n.set_text(&format!("{RULES}/{input}/Text Area/Text"), &shown);
        }
        n.set_text(&format!("{RULES}/SpecialConditionsDropdown/Text"), SPECIAL[rules.special as usize]);
        n.set_active(SPECIAL_INPUT, rules.special != 0);
        let special = match &focus {
            Some((5, text)) => format!("{text}|"),
            _ => if rules.special_amount < 1 { String::new() } else { rules.special_amount.to_string() },
        };
        n.set_text(&format!("{SPECIAL_INPUT}/Text Area/Text"), &special);
        for (i, (panel, lo, hi)) in SLIDER_RANGES.iter().enumerate() {
            let v = slider_get(&rules, i);
            let t = (v - lo) as f32 / (hi - lo) as f32;
            let s = format!("{SLIDERS}/{panel}/Slider");
            n.set_text(&format!("{s}/Handle Slide Area/Handle/Value"), &slider_text(i, v));
            // (Slider.UpdateVisuals: the handle spans the slide area's height at the value; the
            // fill runs from the left to it.)
            if let Some(h) = n.find_mut(&format!("{s}/Handle Slide Area/Handle")) {
                h.rt.amin = vec2(t, 0.0);
                h.rt.amax = vec2(t, 1.0);
            }
            if let Some(f) = n.find_mut(&format!("{s}/Fill Area/Fill")) {
                f.rt.amin = vec2(0.0, 0.0);
                f.rt.amax = vec2(t, 1.0);
            }
            // The default notch marks 100 % (the handle area is inset 40 on each side).
            if let Some(notch) = n.find_mut(&format!("{s}/DefaultNotch")) {
                let d = (100u32.clamp(*lo, *hi) - lo) as f32 / (hi - lo) as f32;
                notch.rt.amin = vec2(d, 0.5);
                notch.rt.amax = vec2(d, 0.5);
                notch.rt.pos.x = 40.0 - 80.0 * d;
            }
        }
        // The towers row: how many are available, the overall max.
        let count = if rules.towers.is_empty() { "All".to_owned() } else { inc.len().to_string() };
        n.set_text(&format!("{MAIN}/CollapsibleArea/Towers/TowersLabel"), &format!("Monkeys Available: {count}"));
        n.set_active(&format!("{MAIN}/CollapsibleArea/Towers/MaxTowersBanner"), rules.max_towers > 0);
        n.set_text(&format!("{MAIN}/CollapsibleArea/Towers/MaxTowersBanner/Txt"), &format!("Max: {}", rules.max_towers));
        // The modifiers included, by name.
        let on: Vec<&str> = MODIFIERS.iter().enumerate().filter(|(i, _)| { let mut r = rules.clone(); *modifier(&mut r, *i) }).map(|(_, m)| m.1).collect();
        n.set_text(&format!("{MAIN}/CollapsibleArea/ModifierSettingsDisplay/Title"), &if on.is_empty() { "Modifiers Included: none".to_owned() } else { format!("Modifiers Included: {}", on.join(", ")) });
        // (A sub-screen hides the main rules, not the editor's background.)
        n.set_active(&format!("{ROOT}/Container/ScrollArea"), sub == Sub::Main);
        n.set_active(&format!("{ROOT}/ChallengeModifierSettings"), sub == Sub::Modifiers);
        n.set_active(&format!("{ROOT}/TowerSelect"), sub == Sub::Towers);
        n.set_active(&format!("{ROOT}/TowerRestrictions"), sub == Sub::Restrictions);
        // ChallengeModifierSettings: a toggle sits in the Included grid when on.
        let slots = format!("{MODS}/Content/ScrollRect/Content");
        if sub == Sub::Modifiers {
            let mut moved: Vec<(Node, bool)> = Vec::new();
            for grid in ["ExcludedSlots", "IncludedSlots"] {
                if let Some(g) = n.find_mut(&format!("{slots}/{grid}")) {
                    for c in std::mem::take(&mut g.children) {
                        let i = MODIFIERS.iter().position(|(m, _)| *m == c.name);
                        let on = i.is_some_and(|i| { let mut r = rules.clone(); *modifier(&mut r, i) });
                        moved.push((c, on));
                    }
                }
            }
            for (c, on) in moved {
                if let Some(g) = n.find_mut(&format!("{slots}/{}", if on { "IncludedSlots" } else { "ExcludedSlots" })) {
                    g.children.push(c);
                }
            }
        }
        if sub == Sub::Towers {
            let (inc_tiles, exc_tiles) = tiles;
            let base = format!("{SELECT}");
            if let Some(g) = n.find_mut(&format!("{base}/IncludedBg/ScrollRect/Viewport/Content/IncludedTowers")) {
                g.children = inc_tiles;
            }
            if let Some(g) = n.find_mut(&format!("{base}/ExcludedBg/ScrollRect/Viewport/Content/ExcludedTowers")) {
                g.children = exc_tiles;
            }
            n.set_text(&format!("{base}/MaxMonkeysBanner/MaxTowersInput/Text Area/Text"),
                &match &focus { Some((6, text)) => format!("{text}|"), _ => if rules.max_towers > 0 { rules.max_towers.to_string() } else { "No limit".to_owned() } });
        }
        if sub == Sub::Restrictions {
            if let Some(g) = n.find_mut(RESTRICT_GRID) {
                g.children = restrict_tiles;
            }
            let b = rules.towers.iter().find(|x| x.tower == restrict_id).map_or([0; 3], |x| x.blocked);
            n.set_text(&format!("{RESTRICT}/Paths/PathBanner/TextContainer/MonkeyName"), &restrict_name);
            n.set_text(&format!("{RESTRICT}/Paths/PathBanner/TextContainer/PathNumber"), &format!("{}-{}-{}", 5 - b[0], 5 - b[1], 5 - b[2]));
            for k in 0..3 {
                let t = (5 - b[k]) as f32 / 5.0;
                let s = format!("{RESTRICT}/Paths/Path {}", k + 1);
                if let Some(h) = n.find_mut(&format!("{s}/Handle Slide Area/Handle")) {
                    h.rt.amin.x = t;
                    h.rt.amax.x = t;
                }
                if let Some(f) = n.find_mut(&format!("{s}/Fill Area/Fill")) {
                    f.rt.amax.x = t;
                }
                // Each tier's circle: named by tier (the upgrades' own icons and names aren't
                // bound), struck out when blocked.
                for u in 1..=5u8 {
                    let c = format!("{s}/Handle Slide Area/Upgrades/Upgrade ({u})/UpgradeButton");
                    n.set_active(&format!("{c}/UpgradeIcon"), false);
                    n.set_active(&format!("{c}/AbilityImage"), false);
                    n.set_active(&format!("{c}/RestrictedIcon"), u > 5 - b[k]);
                    n.set_text(&format!("{c}/UpgradeName"), &format!("Tier {u}"));
                }
            }
        }
    }

    fn commit_focus(&mut self) {
        if let Some((i, text)) = self.focus.take() {
            if i == 6 {
                let v: i32 = text.trim().parse().unwrap_or(-1);
                self.rules.max_towers = if v < 1 { -1 } else { v.min(99) };
            } else {
                input_set(&mut self.rules, i, &text);
            }
        }
    }

    /// Draws the open editor over everything; Some when it closes.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> Option<Closed> {
        if !self.open {
            return None;
        }
        // Typing into the focused field (digits; Backspace; Enter commits).
        if let Some((i, text)) = self.focus.as_mut() {
            let limit = if *i == 6 { 2 } else if *i == 5 { 8 } else { INPUTS[*i].1 };
            while let Some(c) = get_char_pressed() {
                if c.is_ascii_digit() && text.len() < limit {
                    text.push(c);
                }
            }
            if crate::text_input::backspace_repeat() {
                text.pop();
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                self.commit_focus();
            }
        }
        self.bind();
        let Some(mut node) = self.node.take() else { return None };
        let n = &mut node;
        // The main screen scrolls (ScrollArea): the wheel, within the content's height.
        if self.sub == Sub::Main {
            let wheel = mouse_wheel().1;
            // (The last row, the modifiers, ends the content: Everything's own height runs on.)
            let view = n.find(VIEWPORT).map(|v| v.screen);
            let scale = n.find(MAIN).map_or(0.0, |e| if e.rt.size.y > 0.0 { e.unclipped_screen.h / e.rt.size.y } else { 0.0 });
            let last = n.find(&format!("{MAIN}/CollapsibleArea/ModifierSettingsDisplay")).map(|m| m.unclipped_screen);
            let max = match (view, last) {
                (Some(v), Some(m)) if scale > 0.0 && m.h > 0.0 => (self.scroll + (m.bottom() + 40.0 * scale - v.bottom()) / scale).max(0.0),
                _ => f32::MAX,
            };
            if wheel != 0.0 {
                self.scroll -= wheel.signum() * 300.0;
            }
            self.scroll = self.scroll.clamp(0.0, max);
            if let Some(c) = n.find_mut(CONTENT) {
                c.rt.pos.y = self.scroll;
            }
        }
        crate::uitree::block_input(false);
        draw_tree(n, full, ctx);
        let (mx, my) = mouse_position();
        let at = vec2(mx, my);
        let hit = |n: &Node, p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        let click = is_mouse_button_pressed(MouseButton::Left);
        // The modifiers' info panel names the one under the pointer.
        if self.sub == Sub::Modifiers {
            let slots = format!("{MODS}/Content/ScrollRect/Content");
            let hovered = MODIFIERS.iter().find(|(m, _)| hit(n, &format!("{slots}/ExcludedSlots/{m}")) || hit(n, &format!("{slots}/IncludedSlots/{m}")));
            n.set_text(&format!("{MODS}/Content/InfoPanel/Title"), hovered.map_or("Modifiers", |m| m.1));
        }
        // Sliders: drag along the bar; arrows one step; the default button 100 %.
        if self.sub == Sub::Main {
            if !is_mouse_button_down(MouseButton::Left) {
                self.drag = None;
            }
            for (i, (panel, lo, hi)) in SLIDER_RANGES.iter().enumerate() {
                let s = format!("{SLIDERS}/{panel}");
                if click && hit(n, &format!("{s}/Slider")) {
                    self.drag = Some(i);
                }
                if click && hit(n, &format!("{s}/LeftBtn")) {
                    let v = slider_get(&self.rules, i);
                    slider_set(&mut self.rules, i, v.saturating_sub(1));
                }
                if click && hit(n, &format!("{s}/RightBtn")) {
                    let v = slider_get(&self.rules, i);
                    slider_set(&mut self.rules, i, v + 1);
                }
                if click && hit(n, &format!("{s}/DefaultBtn")) {
                    slider_set(&mut self.rules, i, 100);
                }
                if self.drag == Some(i) {
                    if let Some(r) = n.rect(&format!("{s}/Slider/Handle Slide Area")) {
                        let t = ((mx - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                        slider_set(&mut self.rules, i, lo + ((hi - lo) as f32 * t).round() as u32);
                    }
                }
            }
        }
        let mut closed = None;
        if click && self.drag.is_none() {
            let before = self.focus.as_ref().map(|f| f.0);
            match self.sub {
                Sub::Main => {
                    let clicked_input = INPUTS.iter().position(|(p, _)| hit(n, &format!("{RULES}/{p}")))
                        .or_else(|| (self.rules.special != 0 && hit(n, SPECIAL_INPUT)).then_some(5));
                    if clicked_input != before {
                        self.commit_focus();
                    }
                    if let Some(i) = clicked_input {
                        if before != Some(i) {
                            let v = input_get(&self.rules, i);
                            self.focus = Some((i, if v < 0 { String::new() } else { v.to_string() }));
                        }
                    } else if hit(n, &format!("{RULES}/SpecialConditionsDropdown")) {
                        self.rules.special = (self.rules.special + 1) % SPECIAL.len() as u8;
                        if self.rules.special == 0 {
                            self.rules.special_amount = -1;
                        }
                    } else if hit(n, &format!("{MAIN}/CollapsibleArea/ModifierSettingsDisplay/EditBtn")) {
                        self.sub = Sub::Modifiers;
                    } else if hit(n, &format!("{MAIN}/CollapsibleArea/Towers/TowerScrollRect/AddMonkeyButton")) {
                        self.sub = Sub::Towers;
                    } else if hit(n, &format!("{MAIN}/CollapsibleArea/Towers/TowerScrollRect/AddRestrictionsButton")) {
                        // (On a tower still available.)
                        let inc = self.included();
                        if !inc.contains(&self.restricting) || self.towers.get(self.restricting).is_some_and(|t| t.2) {
                            self.restricting = inc.iter().copied().find(|&i| !self.towers[i].2).unwrap_or(self.restricting);
                        }
                        self.sub = Sub::Restrictions;
                    } else if hit(n, &format!("{ROOT}/Reset/ClearBtn")) {
                        self.rules = Challenge::default();
                    } else if hit(n, &format!("{ROOT}/Play/PlayBtn")) {
                        self.commit_focus();
                        closed = Some(Closed::Done(self.rules.clone()));
                    }
                }
                Sub::Modifiers => {
                    let slots = format!("{MODS}/Content/ScrollRect/Content");
                    let i = MODIFIERS.iter().position(|(m, _)| hit(n, &format!("{slots}/ExcludedSlots/{m}")) || hit(n, &format!("{slots}/IncludedSlots/{m}")));
                    if let Some(i) = i {
                        let v = modifier(&mut self.rules, i);
                        *v = !*v;
                    } else if hit(n, &format!("{MODS}/Content/InfoPanel/RemoveBtn")) {
                        for i in 0..MODIFIERS.len() {
                            *modifier(&mut self.rules, i) = false;
                        }
                    } else if !hit(n, &format!("{MODS}/Content")) {
                        self.sub = Sub::Main;
                    }
                }
                Sub::Towers => {
                    let base = SELECT;
                    let inc = self.included();
                    let tile = (0..self.towers.len()).find(|i| {
                        let grid = if inc.contains(i) { "IncludedBg/ScrollRect/Viewport/Content/IncludedTowers" } else { "ExcludedBg/ScrollRect/Viewport/Content/ExcludedTowers" };
                        hit(n, &format!("{base}/{grid}/T{i}"))
                    });
                    let grid_of = |i: usize| if inc.contains(&i) { "IncludedBg/ScrollRect/Viewport/Content/IncludedTowers" } else { "ExcludedBg/ScrollRect/Viewport/Content/ExcludedTowers" };
                    if hit(n, &format!("{base}/MaxMonkeysBanner/MaxTowersInput")) {
                        let v = self.rules.max_towers;
                        self.focus = Some((6, if v < 1 { String::new() } else { v.to_string() }));
                    } else if let Some(i) = tile {
                        self.commit_focus();
                        let g = grid_of(i);
                        let path = format!("{base}/{g}/T{i}");
                        if inc.contains(&i) && hit(n, &format!("{path}/PlusBtn")) {
                            let e = self.entry(i);
                            e.max = if e.max < 0 { 1 } else { (e.max + 1).min(99) };
                        } else if inc.contains(&i) && hit(n, &format!("{path}/MinusBtn")) {
                            let e = self.entry(i);
                            e.max = if e.max <= 1 { -1 } else { e.max - 1 };
                        } else if inc.contains(&i) && !self.towers[i].2 && is_key_down(KeyCode::LeftShift) {
                            // (Shift-click: its path limits.)
                            self.restricting = i;
                            self.sub = Sub::Restrictions;
                        } else if inc.contains(&i) {
                            self.entry(i);
                            let id = self.towers[i].0.clone();
                            self.rules.towers.retain(|t| t.tower != id);
                            // (Excluding the last one leaves "every tower": keep one out.)
                            if self.rules.towers.is_empty() {
                                self.rules.towers.push(ChallengeTower { tower: String::new(), max: 0, blocked: [0; 3] });
                            }
                        } else {
                            self.rules.towers.retain(|t| !t.tower.is_empty());
                            self.entry(i);
                        }
                    } else if !hit(n, &format!("{base}/IncludedBg")) && !hit(n, &format!("{base}/ExcludedBg")) && !hit(n, &format!("{base}/MaxMonkeysBanner")) {
                        self.commit_focus();
                        self.sub = Sub::Main;
                    }
                }
                Sub::Restrictions => {
                    let i = self.restricting;
                    let mut done = false;
                    for k in 0..3 {
                        let s = format!("{RESTRICT}/Paths/Path {}", k + 1);
                        if hit(n, &s) {
                            if let Some(r) = n.rect(&format!("{s}/Handle Slide Area")) {
                                let tier = (((mx - r.x) / r.w.max(1.0)).clamp(0.0, 1.0) * 5.0).round() as u8;
                                self.entry(i).blocked[k] = 5 - tier;
                            }
                            done = true;
                        }
                    }
                    let picked = (0..self.towers.len()).find(|j| hit(n, &format!("{RESTRICT_GRID}/R{j}")));
                    if done {
                    } else if let Some(j) = picked {
                        self.restricting = j;
                    } else if hit(n, &format!("{RESTRICT}/Paths/Buttons/ResetAllButton")) {
                        for t in &mut self.rules.towers {
                            t.blocked = [0; 3];
                        }
                    } else if hit(n, &format!("{RESTRICT}/Paths/Buttons/ApplyAllButton")) {
                        let b = self.entry(i).blocked;
                        for t in &mut self.rules.towers {
                            t.blocked = b;
                        }
                    } else if !hit(n, &format!("{RESTRICT}/Paths")) && !hit(n, &format!("{RESTRICT}/ScrollRect")) {
                        self.sub = Sub::Main;
                    }
                }
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            if self.sub != Sub::Main {
                self.commit_focus();
                self.sub = Sub::Main;
            } else {
                closed = Some(Closed::Cancel);
            }
        }
        self.node = Some(node);
        // (Viewing: whatever was clicked changes nothing; Done only closes.)
        if let Some(v) = &self.view {
            self.rules = v.clone();
            if matches!(closed, Some(Closed::Done(_))) {
                closed = Some(Closed::Cancel);
            }
        }
        if closed.is_some() {
            self.open = false;
            // (An empty "keep one out" marker is no tower.)
            if let Some(Closed::Done(c)) = closed.as_mut() {
                let single = c.towers.len() == 1;
                c.towers.retain(|t| !t.tower.is_empty() || single);
            }
        }
        crate::uitree::block_input(self.open);
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_fields_follow_the_editors_rules() {
        let mut c = Challenge::default();
        input_set(&mut c, 0, "0");
        assert_eq!(c.cash, 0, "cash may be 0");
        input_set(&mut c, 1, "0");
        assert_eq!(c.lives, -1, "lives 0 is not set");
        input_set(&mut c, 1, "200");
        input_set(&mut c, 2, "150");
        assert_eq!(c.max_lives, 200, "max lives at least lives");
        input_set(&mut c, 3, "40");
        input_set(&mut c, 4, "30");
        assert_eq!(c.end_round, 40, "end round at least start");
        input_set(&mut c, 0, "99999999");
        assert_eq!(c.cash, 9_999_999);
        input_set(&mut c, 3, "");
        assert_eq!(c.start_round, -1);
        assert!(c.valid());
    }

    #[test]
    fn sliders_clamp_to_the_editors_range() {
        let mut c = Challenge::default();
        slider_set(&mut c, 0, 9000);
        assert_eq!(c.bloon_speed, 500);
        slider_set(&mut c, 6, 0);
        assert_eq!(slider_text(6, c.removable_cost), "Free");
        slider_set(&mut c, 6, 99999);
        assert_eq!(slider_text(6, c.removable_cost), "Disabled");
        assert!(c.valid());
    }
}

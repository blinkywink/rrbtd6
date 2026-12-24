//! The co-op host's Custom match rules, edited in the game's own Challenge Editor scene
//! (ChallengeEditor.unity): start rules (cash, lives, max lives, start and end round), the special
//! condition, the seven sliders, the modifiers (ChallengeModifierSettings), the towers available
//! with their counts (TowerSelect) and each tower's path limits (TowerRestrictions). The map,
//! difficulty and mode are the lobby's (shown, not edited here); no name, Random or Undo (a room
//! has no saved challenges). Ranges are the editor's (rrbtd6_coop::Challenge::valid). Under the
//! modifiers, the match's mods: a Mods row like the modifiers' opening the modifiers screen again
//! with the mods in its Excluded / Included grids. Not in BTD6 as a co-op lobby feature
//! (DEVIATIONS.md).

use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use crate::community_index::CHOSEN_HERO;
use rrbtd6_coop::{Challenge, ChallengeTower, REMOVABLE_DISABLED};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const ROOT: &str = "Canvas/ChallengeEditor";
const MAIN: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything";
const RULES: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/TopArea/GameModeRules";
const SLIDERS: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/CollapsibleArea/ChallengeSliderSettings/Sliders";
const MODS: &str = "Canvas/ChallengeEditor/ChallengeModifierSettings";
/// The match's mods: the modifiers screen again (cloned in load), its grids holding the mods.
const MOD_SCREEN: &str = "Canvas/ChallengeEditor/ChallengeModSettings";
const MOD_SLOTS: &str = "Canvas/ChallengeEditor/ChallengeModSettings/Content/ScrollRect/Content";
/// The main screen's Mods row: 58.0's own (AddModsSettingsDisplay: Add Mods, its Add and Edit
/// buttons and a strip of the mods added, above the modifiers), or before 58.0
/// ModifierSettingsDisplay's again under the modifiers (its title naming the mods).
const GAME_MOD_ROW: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/CollapsibleArea/AddModsSettingsDisplay";
const MOD_ROW: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/CollapsibleArea/ModsDisplay";
/// The game's row's strip of mods (ChallengeEditorModCell's).
const MOD_STRIP: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/CollapsibleArea/AddModsSettingsDisplay/Bg/Scroll/Viewport/Content";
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
const MODS_HINT: &str = "Click a mod to move it between Excluded and Included. Mods start off and apply on top of these rules.";
const MAP_PANEL: &str = "Canvas/ChallengeEditor/Container/ScrollArea/Viewport/Content/Everything/TopArea/MapSelect";
/// How far the top section moves up: the space of the hidden challenge name and Random button.
const TOP_BAND: f32 = 330.0;
const CUSTOM_MAP_BTN: &str = "CustomMapBtn";
/// Custom Map's icon: a brown-rimmed map button of the main menu atlas.
const CUSTOM_MAP_ICON: &str = "MapIntermediateBtn";
const MODS_VIEW_HINT: &str = "The host's mods for this match.";
/// A mod without its own icon: the Mods page's (mod_browser.rs MODS_BUTTON_SPRITE).
const MOD_ICON: &str = "MainMenuUiAtlas/EditChallengeIcon";
/// The modifier grids' row pitch (GridLayoutGroup: 210 tall cells, 35 apart).
const SLOT_ROW: f32 = 245.0;
const PRESETS_BTN: &str = "PresetsBtn";
const PRESETS_SAVE_BTN: &str = "PresetsSaveBtn";
const PRESETS_SCREEN: &str = "PresetsScreen";
/// A mod's settings for this match (ours), over the dimmed editor as its sub-screens open.
const MOD_SETTINGS_SCREEN: &str = "ModSettingsScreen";
/// The gear on a mod's cell (the game's settings button, Ui/SettingsBtn) that opens it.
const GEAR_SPRITE: &str = "SettingsBtn";
/// The presets list: rows shown at once, a row's box (width, height) and pitch (height + gap),
/// the panel's top and its padding round the rows (canvas units, from the screen's centre).
const PRESET_ROWS: usize = 5;
const PRESET_W: f32 = 2500.0;
const PRESET_ROW_H: f32 = 220.0;
const PRESET_GAP: f32 = 28.0;
const PRESET_PITCH: f32 = PRESET_ROW_H + PRESET_GAP;
const PRESET_TOP: f32 = 560.0;
/// The toolbar over the panel: its buttons' height.
const PRESET_BAR: f32 = 180.0;
const PRESET_PAD: f32 = 60.0;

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
    Mods,
    Towers,
    Restrictions,
    /// The presets list (ours): apply, save, rename and delete setups.
    Presets,
    /// A mod's settings for this match only (ours: `Challenge::mod_settings`), opened by the gear
    /// on its cell in the Mods row; the mod is `setting_mod` (an index into `mods`).
    ModSettings,
}

/// What closing the editor did.
pub enum Closed {
    /// Done: use these rules and these mods (their IDs, sorted).
    Done(Challenge, Vec<String>),
    /// Back without changes.
    Cancel,
    /// The host's map buttons (Custom setup): keep these rules and mods, then pick the match's
    /// map: `custom` false opens the game's map picker, true the community custom-map browser.
    Map { rules: Challenge, mods: Vec<String>, custom: bool },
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
    /// The mods the host can add (or, viewing, the room's), the ones added, the guest's look at
    /// them, the mods grid's tile and scroll, and whether their icons are registered.
    mods: Vec<ModEntry>,
    picked: Vec<String>,
    view_mods: Option<Vec<String>>,
    mod_tile: Option<Node>,
    /// The game's Add Mods row's cell (58.0), and the row's path.
    mod_cell: Option<Node>,
    mod_row: &'static str,
    mods_scroll: f32,
    mod_icons: bool,
    /// The mod whose settings Sub::ModSettings shows (index into `mods`).
    setting_mod: usize,
    tower_sets: HashMap<String, u8>,
    tower_upgrades: HashMap<String, Vec<RestrictionUpgrade>>,
    upgrade_icons: HashMap<String, String>,
    upgrade_abilities: HashSet<String>,
    /// The match's map as the lobby shows it (the Map button's label).
    map_label: String,
    /// The map's picture (its sprite), none: a custom map's icon.
    map_sprite: Option<String>,
    /// Presets (ours; presets.rs): the profile folder, the saved list, the list's first row, the
    /// match's map key (saved into a preset) and a map a preset applied for the screen to take.
    root: PathBuf,
    presets: crate::presets::Presets,
    presets_scroll: f32,
    /// A press on the presets list: the pointer's y and the scroll then, whether it has moved
    /// (a drag scrolls; a press that doesn't move applies the row), and that row's preset.
    preset_drag: Option<(f32, f32, bool, Option<String>)>,
    map_key: String,
    map_change: Option<String>,
    /// The preset buttons' prototypes (blue, green, red) and the list panel's background.
    preset_protos: Option<(Node, Node, Node)>,
    preset_bg: Option<Node>,
    /// The catalogue's mods (fetched when the editor opens) and its worker; the mods being
    /// installed for a preset, which are added to the match as they arrive.
    catalog: crate::mod_catalog::Worker,
    catalogue: Option<Vec<crate::mod_catalog::CatalogMod>>,
    installing: Vec<String>,
    /// The CommonPopup asking something of the player, and its node.
    ask: Option<Ask>,
    popup: Option<Node>,
    /// The mods of the preset last applied (those installed later join the match).
    wanted: Vec<String>,
    /// The preset being renamed in place: its name, the text typed, and whether Enter was refused
    /// (an empty or taken name).
    renaming: Option<(String, String, bool)>,
    /// The presets screen's background: the menu backdrop the screen under the editor drew (the
    /// Custom Match screen's), or a blurred snapshot when there is none.
    blur: Option<crate::menus::Backdrop>,
    backdrop: Option<crate::menus::Backdrop>,
}

/// What the presets' popup is asking.
enum Ask {
    /// A name for a new preset, or the new name of one (its old name).
    Name { rename: Option<String>, text: String },
    Overwrite(crate::presets::Preset),
    Delete(String),
    /// Mods a preset needs that the catalogue has (ids).
    Download(Vec<String>),
    Note(String),
}

#[derive(Clone, Debug)]
struct RestrictionUpgrade {
    name: String,
    path: usize,
    tier: usize,
    icon: Option<String>,
}

/// A mod the Mods section lists.
#[derive(Clone, Debug, PartialEq)]
pub struct ModEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<PathBuf>,
    /// Why it can't be added (a BTD6 Mod Editor mod RustTD6 can't import yet).
    pub issue: Option<String>,
    /// The round sets the mod makes (its `round_set` content edits): the match can play one.
    pub round_sets: Vec<String>,
    /// The mod's own settings (its manifest's `settings`, less Sandbox's starting cash and lives,
    /// which a Custom match doesn't use) and the player's values for them (Mod Manager): what a
    /// match plays with unless its rules set their own (`Challenge::mod_settings`).
    pub settings: crate::modding::SandboxSettings,
    pub values: std::collections::BTreeMap<String, f64>,
}

/// The round sets the mods added to the match offer: (set id, what the button shows), one per set,
/// the mod's name (with the id when it makes several). Only ids a challenge accepts
/// (`Challenge::valid`: alphanumeric and `_`).
fn round_set_options(mods: &[ModEntry], picked: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for m in mods.iter().filter(|m| picked.contains(&m.id)) {
        for id in &m.round_sets {
            if id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || out.iter().any(|(o, _): &(String, String)| o == id) {
                continue;
            }
            out.push((id.clone(), if m.round_sets.len() > 1 { format!("{} / {id}", m.name) } else { m.name.clone() }));
        }
    }
    out
}
/// The next choice after `current` (the mode's own rounds, then each set, then back).
fn next_round_set(current: Option<&String>, options: &[(String, String)]) -> Option<String> {
    let at = current.and_then(|c| options.iter().position(|o| o.0 == *c));
    match at {
        None if current.is_none() => options.first().map(|o| o.0.clone()),
        // (A set no mod offers any more goes back to the mode's rounds.)
        None => None,
        Some(i) => options.get(i + 1).map(|o| o.0.clone()),
    }
}
/// The ids of the round sets a manifest's content makes.
fn manifest_round_sets(m: &crate::modding::Manifest) -> Vec<String> {
    m.content.iter().filter_map(|e| if let crate::modding::content::Edit::RoundSet { id, .. } = e { Some(id.clone()) } else { None }).collect()
}

/// The mods for the Mods section: the room's (`room`, a guest's view), or the host's installed
/// ones (the Mods page's list: RustTD6 mods and BTD6 Mod Editor imports; the ones the import
/// couldn't convert listed with why). Invalid folders aren't listed.
pub fn mod_entries(root: &Path, room: Option<&[rrbtd6_coop::ModPackage]>) -> Vec<ModEntry> {
    let dir = crate::modding::directory(root);
    let icon = |folder: &str, rel: Option<&str>| crate::modding::mod_png(&dir.join(folder), rel.unwrap_or("icon.png"), 1024 * 1024, 512);
    if let Some(packages) = room {
        return packages.iter().map(|p| {
            let m = crate::modding::Manifest::parse(p.manifest.as_bytes()).ok();
            ModEntry { id: p.id.clone(), name: m.as_ref().map_or_else(|| p.id.clone(), |m| m.name.clone()), description: m.as_ref().map(|m| m.description.clone()).unwrap_or_default(),
                icon: icon(&p.id, m.as_ref().and_then(|m| m.icon.as_deref())), issue: None, round_sets: m.as_ref().map(manifest_round_sets).unwrap_or_default(),
                // (A guest only looks: the host's values aren't in the room's packages.)
                settings: Default::default(), values: Default::default() }
        }).collect();
    }
    let catalog = crate::modding::Catalog::scan(&dir);
    let overrides = crate::modding::overrides(root);
    let mut out: Vec<ModEntry> = catalog.entries.iter().filter_map(|e| e.manifest.as_ref().ok().map(|m| ModEntry {
        id: m.id.clone(), name: m.name.clone(), description: m.description.clone(), icon: icon(&e.folder, m.icon.as_deref()), issue: None, round_sets: manifest_round_sets(m),
        settings: crate::modding::SandboxSettings { custom: m.settings.custom.clone(), ..Default::default() },
        values: m.resolved(&overrides).map(|r| r.values).unwrap_or_else(|_| m.default_values()) })).collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    for s in crate::official_mods::skipped(&dir) {
        out.push(ModEntry { id: format!("btd6:{}", s.source), name: s.name, description: String::new(), icon: None, round_sets: Vec::new(), settings: Default::default(), values: Default::default(),
            issue: Some(format!("Made with BTD6's Mod Editor; RustTD6 can't import it yet: {}.", s.why.join("; "))) });
    }
    out
}
/// A mod's setting as this match plays it: the match's own value, else the player's.
fn match_setting(rules: &Challenge, m: &ModEntry, key: &str) -> Option<f64> {
    rules.mod_settings.get(&m.id).and_then(|v| v.get(key)).copied().or_else(|| m.values.get(key).copied())
}
/// The settings page's - / +: the match's copy of the value moves one step (the player's own
/// settings, `m.values` and settings.json, never change).
fn step_match_setting(rules: &mut Challenge, m: &ModEntry, key: &str, direction: f64) {
    let (Some(control), Some(value)) = (m.settings.control(key), match_setting(rules, m, key)) else { return };
    let next = control.adjust(value, direction);
    if next != value {
        rules.mod_settings.entry(m.id.clone()).or_default().insert(key.to_owned(), next);
    }
}
fn place(n: &mut Node, anchor: Vec2, pivot: Vec2, pos: Vec2, size: Vec2) {
    n.rt.amin = anchor;
    n.rt.amax = anchor;
    n.rt.pivot = pivot;
    n.rt.pos = pos;
    n.rt.size = size;
}
/// 58.0's ChallengeEditorModCell as a mod added: its panel with the mod's icon over its name and
/// the cell's remove button in the corner (the cell's creation thumbnail and author bar are
/// the game's online creations': not here).
fn mod_sprite(m: &ModEntry) -> String {
    if m.icon.is_some() { format!("coop-mods/{}/icon", m.id) } else { MOD_ICON.to_owned() }
}
/// A mod cell's size in the compact strip.
const MOD_CELL: (f32, f32) = (340.0, 250.0);
fn mod_cell(row: &Node) -> Option<Node> {
    let mut cell = row.find("Bg/Scroll/Viewport/Content/ChallengeEditorModCell")?.clone();
    let mut remove = cell.find("RemoveBtn")?.clone();
    let mut icon = row.find("AddBtn/Bg/Icon")?.clone();
    let mut name = row.find("Title")?.clone();
    cell.layout = None;
    cell.active = true;
    cell.le_pref = vec2(MOD_CELL.0, MOD_CELL.1);
    cell.rt.size = vec2(MOD_CELL.0, MOD_CELL.1);
    let centre = vec2(0.5, 0.5);
    icon.name = "Icon".into();
    place(&mut icon, centre, centre, vec2(0.0, 45.0), vec2(140.0, 140.0));
    if let Some(img) = &mut icon.img {
        img.preserve = true;
    }
    name.name = "Name".into();
    place(&mut name, centre, centre, vec2(0.0, -75.0), vec2(MOD_CELL.0 - 30.0, 80.0));
    if let Some(t) = &mut name.txt {
        t.h = 2;
        t.auto = true;
        t.min = 30.0;
        t.max = t.size.max(60.0);
    }
    place(&mut remove, vec2(1.0, 1.0), vec2(1.0, 1.0), vec2(-8.0, -8.0), vec2(70.0, 70.0));
    remove.active = true;
    cell.children = vec![icon, name, remove];
    Some(cell)
}
/// The game's Add Mods row at a third of its height: the panel, the strip's scroll area and the
/// Add button shortened, the Edit button (the same screen as Add) hidden, the title at the corner.
const MOD_ROW_H: f32 = 380.0;
fn compact_mod_row(row: &mut Node) {
    row.rt.size.y = MOD_ROW_H;
    row.le_pref.y = MOD_ROW_H;
    // The strip's panel under the title.
    if let Some(bg) = row.find_mut("Bg") {
        bg.rt.size.y = 290.0;
        bg.rt.pos.y = -45.0;
    }
    if let Some(scroll) = row.find_mut("Bg/Scroll") {
        scroll.rt.size.y = 270.0;
        scroll.rt.pos.y = 0.0;
    }
    if let Some(content) = row.find_mut("Bg/Scroll/Viewport/Content") {
        content.rt.size.y = 270.0;
    }
    if let Some(add) = row.find_mut("AddBtn") {
        add.rt.pos.y = -45.0;
        add.rt.scale = vec2(0.88, 0.88);
    }
    row.set_active("EditBtn", false);
    if let Some(title) = row.find_mut("Title") {
        title.rt.pos.y = MOD_ROW_H / 2.0 - 48.0;
    }
}
/// The Mods row's title: the mods added, by name.
fn mods_title(mods: &[ModEntry], picked: &[String]) -> String {
    let names: Vec<&str> = mods.iter().filter(|m| picked.contains(&m.id)).map(|m| m.name.as_str()).collect();
    if names.is_empty() { "Mods Included: none".to_owned() } else { format!("Mods Included: {}", names.join(", ")) }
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

/// A game-styled blue button (the editor's Reset button restyled, MainMenuUiAtlas BlueBtnLong),
/// its label at `Btn/Label`, with a brown-rimmed icon (a sprite of the atlas) at its left.
fn blue_button(proto: &Node, name: &str, icon: Option<&str>) -> Node {
    let mut b = proto.clone();
    b.name = name.into();
    if let Some(inner) = b.children.first_mut() {
        inner.name = "Btn".into();
        if let Some(img) = inner.img.as_mut() { img.sprite = Some("BlueBtnLong".into()); }
        if let Some(label) = inner.children.first_mut() {
            if let Some(t) = label.txt.as_mut() { t.auto = true; t.min = 30.0; t.max = t.size.max(60.0); }
            if icon.is_some() {
                label.rt.pos.x += 90.0;
                label.rt.size.x -= 180.0;
            }
        }
        if let Some(icon) = icon {
            inner.children.push(Node::from_json(&serde_json::json!({"name":"Icon","active":true,
                "rect":{"anchor_min":[0.5,0.5],"anchor_max":[0.5,0.5],"pos":[-190.0,0.0],"size":[170.0,170.0],"pivot":[0.5,0.5],"scale":[1.0,1.0]},
                "comps":[{"type":"Image","enabled":true,"sprite":icon}]})));
        }
    }
    b
}

/// A square button of the game's editor lists: `plate` (its square button sprite) with `icon` on it.
fn icon_button(name: &str, plate: &str, icon: &str, pos: Vec2, size: f32) -> Node {
    let inner = size * 0.6;
    Node::from_json(&serde_json::json!({"name": name, "active": true,
        "rect": {"anchor_min": [0.5, 0.5], "anchor_max": [0.5, 0.5], "pos": [pos.x, pos.y], "size": [size, size], "pivot": [0.5, 0.5], "scale": [1.0, 1.0]},
        "comps": [{"type": "Image", "enabled": true, "sprite": plate, "m_Type": 1}],
        "children": [{"name": "Icon", "active": true,
            "rect": {"anchor_min": [0.5, 0.5], "anchor_max": [0.5, 0.5], "pos": [0.0, 0.0], "size": [inner, inner], "pivot": [0.5, 0.5], "scale": [1.0, 1.0]},
            "comps": [{"type": "Image", "enabled": true, "sprite": icon, "m_PreserveAspect": 1}], "children": []}]}))
}

/// A button of the presets UI: `proto` (a blue_button, the Play button or the Reset button) at
/// `pos` with `size`, centre anchored, reading `label`; its hit area is the node itself.
fn small_button(proto: &Node, name: &str, label: &str, pos: Vec2, size: Vec2) -> Node {
    let mut b = proto.clone();
    b.name = name.into();
    b.active = true;
    place(&mut b, vec2(0.5, 0.5), vec2(0.5, 0.5), pos, size);
    if let Some(inner) = b.children.first_mut() {
        inner.name = "Btn".into();
        place(inner, vec2(0.5, 0.5), vec2(0.5, 0.5), Vec2::ZERO, size);
        if let Some(text) = inner.find_mut("Label") {
            if let Some(t) = text.txt.as_mut() { t.auto = true; t.min = 24.0; t.max = t.size.max(60.0); }
        }
        inner.set_text("Label", label);
    }
    b
}

/// The map select screen's Custom buttons, in the Mod Manager button's style (the foreground's
/// ModManagerButton: brown plate, icon left, text right) with the challenge editor's own icon
/// (clipboard and pencil), stacked at the bottom left `above` units above the corner, above the Mod Manager button.
pub fn corner_button(mod_manager: &Node, name: &str, label: &str, above: f32) -> Node {
    let mut btn = mod_manager.clone();
    btn.name = "Btn".into();
    btn.set_active("JewelIcon", false);
    btn.set_active("UpdatePip", false);
    btn.set_sprite("Icon", Some(MOD_ICON));
    if let Some(i) = btn.find_mut("Icon").and_then(|x| x.img.as_mut()) { i.preserve = true; }
    btn.set_text("Text", label);
    let mut wrapper = Node::from_json(&serde_json::json!({"name": name, "active": true,
        "rect": {"anchor_min": [0.0, 0.0], "anchor_max": [0.0, 0.0], "pos": [-19.0, above], "size": [400.0, 150.0], "pivot": [0.0, 0.0], "scale": [1.0, 1.0]}, "comps": []}));
    wrapper.children.push(btn);
    wrapper
}

impl ChallengeEditor {
    /// Done reads Play (a solo Custom match starts when it closes); set after `open`.
    pub fn set_done_label(&mut self, label: &str) {
        if let Some(n) = self.node.as_mut() {
            n.set_text(&format!("{ROOT}/Play/PlayBtn/Label"), label);
        }
    }

    pub fn load(root: &Path, loc: std::collections::HashMap<String, String>) -> Self {
        let node = crate::menus::scene(&root.join("ui/prefabs/ChallengeEditor.json")).map(|mut n| {
            // No saved challenges or map choice here: the lobby has the map.
            for p in ["TopArea/Title", "TopArea/RandomBtn", "TopArea/UndoChangesBtn",
                      "TopArea/GameModeRules/SpecialConditionInputGroup/SpecialConditionAutoToggle",
                      "TopArea/GameModeRules/SpecialConditionInputGroup/SpecialConditionAutoLabel"] {
                n.set_active(&format!("{MAIN}/{p}"), false);
            }
            for p in ["ChallengeMapSelect", "MapSelect", "TopInfo/Panel"] {
                n.set_active(&format!("{ROOT}/{p}"), false);
            }
            // Double Cash and Fast Track don't exist in the clone.
            for p in ["DoubleCashToggle", "FastTrackToggle"] {
                n.set_active(&format!("{MODS}/Content/ScrollRect/Content/ExcludedSlots/{p}"), false);
            }
            for p in [
                format!("{SELECT}/IncludedBg/ScrollRect/Viewport/Content/IncludedSlots"),
                format!("{SELECT}/ExcludedBg/ScrollRect/Viewport/Content/ExcludedSlots"),
                format!("{RESTRICT}/ScrollRect/Content/ExcludedSlots"),
            ] {
                n.set_active(&p, false);
            }
            // Inset the main scroll viewport so scrolled rows clip cleanly below TopInfo.
            if let Some(vp) = n.find_mut(VIEWPORT) {
                vp.rt.pos.y -= 80.0;
                vp.rt.size.y -= 160.0;
            }
            n.set_active(&format!("{ROOT}/Play"), true);
            n.set_text(&format!("{ROOT}/Play/PlayBtn/Label"), "Done");
            n.set_text(&format!("{ROOT}/TopInfo/Title"), "Custom Rules");
            // Done left of Reset, both sized cleanly so Done clears TopInfo/Banner (-728..+728) and
            // Reset (the game's 590 wide ones overlap here).
            if let Some(play) = n.find_mut(&format!("{ROOT}/Play")) {
                play.rt.pos.x = 1015.0;
                play.rt.size.x = 540.0;
            }
            if let Some(btn) = n.find_mut(&format!("{ROOT}/Play/PlayBtn")) {
                btn.rt.pos.x = -270.0;
                btn.rt.size.x = 540.0;
            }
            if let Some(reset) = n.find_mut(&format!("{ROOT}/Reset")) {
                reset.rt.pos.x = 1595.0;
                reset.rt.size.x = 540.0;
            }
            if let Some(btn) = n.find_mut(&format!("{ROOT}/Reset/ClearBtn")) {
                btn.rt.size.x = 540.0;
            }
            // The game's map panel (MapSelect: the map's picture and name over a brown insert, its plus
            // button) stays; Custom Map hangs under it, in the panel's free space. The rest of the
            // top section starts higher, where the hidden challenge name and Random button were.
            let custom_map = n.find(&format!("{ROOT}/Reset")).cloned().map(|r| {
                let mut b = small_button(&blue_button(&r, "Blue", None), CUSTOM_MAP_BTN, "Custom Map", vec2(-10.0, -925.0), vec2(620.0, 140.0));
                place(&mut b, vec2(0.5, 1.0), vec2(0.5, 0.5), vec2(-10.0, -925.0), vec2(620.0, 140.0));
                b
            });
            if let (Some(b), Some(map)) = (custom_map, n.find_mut(&format!("{MAIN}/TopArea/MapSelect"))) { map.children.push(b); }
            for p in ["TopArea", "CollapsibleArea"] {
                if let Some(x) = n.find_mut(&format!("{MAIN}/{p}")) { x.rt.pos.y += TOP_BAND; }
            }
            if let Some(rules) = n.find_mut(RULES) {
                // The round set (a mod's): the special condition's dropdown again, in the right
                // column on that row (its amount input sits left of it); shown only when a mod
                // added to the match makes round sets. Not in BTD6's editor (DEVIATIONS.md).
                if let Some(mut d) = rules.children.iter().find(|c| c.name == "SpecialConditionsDropdown").cloned() {
                    d.name = "RoundSetDropdown".into();
                    d.children.retain(|c| c.name == "Text");
                    d.active = false;
                    d.rt.pos.x = 960.0;
                    d.rt.size.x = 480.0;
                    if let Some(t) = d.children.first_mut().and_then(|c| c.txt.as_mut()) {
                        t.auto = true;
                        t.min = 30.0;
                        t.max = t.size.max(60.0);
                    }
                    rules.children.push(d);
                }
            }
            // The modifiers' info panel: what to do (a hovered modifier's name over it).
            n.set_text(&format!("{MODS}/Content/InfoPanel/Title"), "Modifiers");
            n.set_text(&format!("{MODS}/Content/InfoPanel/Description"), MODIFIERS_HINT);
            // The Mods section: 58.0's own row, else the modifiers' row again at the bottom; and
            // the modifiers' screen again for the mods.
            if let Some(area) = n.find_mut(&format!("{MAIN}/CollapsibleArea")).filter(|a| !a.children.iter().any(|c| c.name == "AddModsSettingsDisplay")) {
                if let Some(mut row) = area.children.iter().find(|c| c.name == "ModifierSettingsDisplay").cloned() {
                    row.name = "ModsDisplay".into();
                    area.children.push(row);
                }
            }
            // The Mods row first, above the towers and every slider, as one compact strip: the
            // game's Add button (its Edit button is the same screen) and the mods added.
            if let Some(area) = n.find_mut(&format!("{MAIN}/CollapsibleArea")) {
                if let Some(at) = area.children.iter().position(|c| c.name == "AddModsSettingsDisplay" || c.name == "ModsDisplay") {
                    let row = area.children.remove(at);
                    area.children.insert(0, row);
                }
            }
            if let Some(row) = n.find_mut(GAME_MOD_ROW) {
                compact_mod_row(row);
            }
            if let Some(editor) = n.find_mut(ROOT) {
                if let Some(at) = editor.children.iter().position(|c| c.name == "ChallengeModifierSettings") {
                    let mut screen = editor.children[at].clone();
                    screen.name = "ChallengeModSettings".into();
                    editor.children.insert(at + 1, screen);
                }
            }
            n.set_text(&format!("{MOD_SCREEN}/Content/ExcludedBanner/ExcludedLbl"), "Mods Excluded");
            n.set_text(&format!("{MOD_SCREEN}/Content/IncludedBanner/IncludedLbl"), "Mods Included");
            n.set_text(&format!("{MOD_SCREEN}/Content/InfoPanel/Title"), "Mods");
            n.set_text(&format!("{MOD_SCREEN}/Content/InfoPanel/Description"), MODS_HINT);
            n
        });
        let mut node = node;
        // The towers strip's tile; the strip lists the towers available (filled in bind).
        let strip_tile = node.as_mut().and_then(|n| n.find_mut(STRIP)).and_then(|s| std::mem::take(&mut s.children).into_iter().next());
        // The mods grids' tile (a modifier's), the grids emptied.
        let mut mod_tile = None;
        let mod_cell = node.as_ref().and_then(|n| n.find(GAME_MOD_ROW)).and_then(mod_cell);
        let mod_row = if node.as_ref().is_some_and(|n| n.find(GAME_MOD_ROW).is_some()) { GAME_MOD_ROW } else { MOD_ROW };
        if let Some(n) = node.as_mut() {
            if let Some(strip) = n.find_mut(MOD_STRIP) {
                strip.children.clear();
            }
            for grid in ["ExcludedSlots", "IncludedSlots"] {
                if let Some(g) = n.find_mut(&format!("{MOD_SLOTS}/{grid}")) {
                    let tiles = std::mem::take(&mut g.children);
                    if mod_tile.is_none() {
                        mod_tile = tiles.into_iter().next();
                    }
                }
            }
        }
        // Presets: the buttons' prototypes, the list panel's background, the Presets button on the
        // mods row and the list's screen (filled in bind).
        let preset_protos = node.as_ref().and_then(|n| {
            let (reset, play) = (n.find(&format!("{ROOT}/Reset"))?.clone(), n.find(&format!("{ROOT}/Play"))?.clone());
            Some((blue_button(&reset, "Blue", None), play, reset))
        });
        let preset_bg = node.as_ref().and_then(|n| n.find(&format!("{mod_row}/Bg")).cloned()).map(|mut b| { b.children.clear(); b });
        if let (Some(n), Some((blue, _, _))) = (node.as_mut(), preset_protos.as_ref()) {
            // Top left, outside the panel (they change the whole setup): Presets and Save.
            let buttons: Vec<Node> = [(PRESETS_BTN, "Presets", -1595.0), (PRESETS_SAVE_BTN, "Save", -1015.0)].iter().map(|(name, label, x)| {
                let mut b = small_button(blue, name, label, vec2(*x, -150.0), vec2(540.0, 180.0));
                place(&mut b, vec2(0.5, 1.0), vec2(0.5, 0.5), vec2(*x, -150.0), vec2(540.0, 180.0));
                b
            }).collect();
            if let Some(root_node) = n.find_mut(ROOT) {
                // (Beside Play and Reset, under the sub-screens' Lightbox.)
                let at = root_node.children.iter().position(|c| c.name == "TopInfo").map_or(root_node.children.len(), |i| i + 1);
                root_node.children.splice(at..at, buttons);
                for screen in [PRESETS_SCREEN, MOD_SETTINGS_SCREEN] {
                    root_node.children.push(Node::from_json(&serde_json::json!({"name":screen,"active":false,
                        "rect":{"anchor_min":[0.0,0.0],"anchor_max":[1.0,1.0],"pos":[0.0,0.0],"size":[0.0,0.0],"pivot":[0.5,0.5],"scale":[1.0,1.0]},"comps":[]})));
                }
            }
        }
        let mut tower_sets = HashMap::new();
        let mut tower_upgrades: HashMap<String, Vec<RestrictionUpgrade>> = HashMap::new();
        if let Some(game_json) = std::fs::read_to_string(root.join("game/game.json")).ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        {
            for list in ["shop", "heroes"] {
                for row in game_json[list].as_array().into_iter().flatten() {
                    if let Some(id) = row["id"].as_str() {
                        let set = row["set"].as_u64().unwrap_or(if list == "heroes" { 16 } else { 1 }) as u8;
                        tower_sets.insert(id.to_string(), set);
                    }
                }
            }
            if let Some(tt) = game_json["tower_tiers"].as_object() {
                for (id, entry) in tt {
                    let ups = entry["upgrades"].as_array().into_iter().flatten().map(|u| RestrictionUpgrade {
                        name: u["name"].as_str().unwrap_or("").to_string(),
                        path: u["path"].as_u64().unwrap_or(0) as usize,
                        tier: u["tier"].as_u64().unwrap_or(0) as usize,
                        icon: u["icon"].as_str().map(str::to_string),
                    }).collect();
                    tower_upgrades.insert(id.clone(), ups);
                }
            }
        }
        let mut upgrade_icons = HashMap::new();
        for e in std::fs::read_dir(root.join("ui/upgrades")).into_iter().flatten().flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            if let Some(stem) = f.strip_suffix(".png") {
                upgrade_icons.insert(crate::ui::icon_key(stem), stem.to_string());
            }
        }
        let upgrade_abilities: HashSet<String> = std::fs::read_to_string(root.join("ui/runtime/upgrade_abilities.json")).ok()
            .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Self { node, open: false, sub: Sub::Main, rules: Challenge::default(), focus: None, drag: None, towers: Vec::new(), restricting: 0, loc, view: None, scroll: 0.0, strip_tile,
            mods: Vec::new(), picked: Vec::new(), view_mods: None, mod_tile, mod_cell, mod_row, mods_scroll: 0.0, mod_icons: false, setting_mod: 0,
            tower_sets, tower_upgrades, upgrade_icons, upgrade_abilities, map_label: String::new(), map_sprite: None,
            root: root.to_owned(), presets: crate::presets::Presets::load(root), presets_scroll: 0.0, preset_drag: None, map_key: String::new(), map_change: None, preset_protos, preset_bg,
            catalog: crate::mod_catalog::Worker::new(root), catalogue: None, installing: Vec::new(), ask: None, popup: None, wanted: Vec::new(), renaming: None, blur: None, backdrop: None }
    }

    /// The map's name for the Map button (set before `open`).
    pub fn set_map_label(&mut self, name: &str) {
        self.map_label = name.to_owned();
    }

    /// The map panel's picture: the map's sprite, none for a custom map.
    pub fn set_map_sprite(&mut self, sprite: Option<&str>) {
        self.map_sprite = sprite.map(str::to_owned);
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens on `rules` (a room's, or the defaults), with the lobby's difficulty and mode names
    /// shown, every tower the shop has, the mods that can be added (`mod_entries`) and the ones
    /// added (`picked`).
    #[allow(clippy::too_many_arguments)]
    pub fn open(&mut self, rules: Challenge, view_only: bool, difficulty: &str, mode: &str, towers: Vec<(String, Option<String>, bool)>, mods: Vec<ModEntry>, picked: Vec<String>) {
        self.view = view_only.then(|| rules.clone());
        self.rules = rules;
        self.view_mods = view_only.then(|| picked.clone());
        self.mods = mods;
        self.picked = picked;
        self.mods_scroll = 0.0;
        self.mod_icons = false;
        self.presets = crate::presets::Presets::load(&self.root);
        self.presets_scroll = 0.0;
        self.preset_drag = None;
        self.renaming = None;
        self.ask = None;
        if !view_only && self.catalogue.is_none() { self.catalog.fetch_index(); }
        // (A shop entry without an icon: its MonkeyIcons sprite by id.)
        self.towers = towers.into_iter().map(|(id, icon, hero)| { let icon = icon.or_else(|| (id != CHOSEN_HERO).then(|| format!("{id}Icon"))); (id, icon, hero) }).collect();
        // Heroes have no upgrade paths: the restrictions open on the first tower.
        self.restricting = self.towers.iter().position(|t| !t.2).unwrap_or(0);
        self.open = true;
        self.sub = Sub::Main;
        // Autotest: RRBTD6_CHALLENGE_SUB=modifiers|towers|restrictions|modsettings opens on that
        // screen; RRBTD6_CHALLENGE_MODS=<id,id> adds those mods (modsettings: the first with settings).
        if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
            if let Ok(ids) = std::env::var("RRBTD6_CHALLENGE_MODS") {
                self.picked = ids.split(',').filter(|id| self.mods.iter().any(|m| m.id == *id)).map(str::to_owned).collect();
            }
            self.setting_mod = self.mods.iter().position(|m| self.picked.contains(&m.id) && !m.settings.is_empty()).unwrap_or(0);
            self.sub = match std::env::var("RRBTD6_CHALLENGE_SUB").as_deref() {
                Ok("modsettings") => Sub::ModSettings,
                Ok("modifiers") => Sub::Modifiers,
                Ok("towers") => Sub::Towers,
                Ok("restrictions") => Sub::Restrictions,
                Ok("mods") => Sub::Mods,
                Ok("presets") => Sub::Presets,
                _ => Sub::Main,
            };
        }
        // Autotest: RRBTD6_PRESET_RENAME=<name> opens that preset's name field; RRBTD6_PRESET_DELETE=<name>
        // asks to delete it (screenshots).
        if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
            self.renaming = std::env::var("RRBTD6_PRESET_RENAME").ok().map(|n| (n.clone(), n, false));
            // RRBTD6_PRESET_SCROLL=<canvas units>: the list scrolled that far.
            if let Some(v) = std::env::var("RRBTD6_PRESET_SCROLL").ok().and_then(|v| v.parse().ok()) { self.presets_scroll = v; }
            if let Ok(n) = std::env::var("RRBTD6_PRESET_DELETE") { self.ask = Some(Ask::Delete(n)); }
        }
        self.focus = None;
        self.drag = None;
        self.scroll = if std::env::var_os("RRBTD6_AUTOTEST").is_some() { std::env::var("RRBTD6_CHALLENGE_SCROLL").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0) } else { 0.0 };
        if let Some(n) = self.node.as_mut() {
            n.set_text(&format!("{RULES}/DifficultyDropdown/Text"), difficulty);
            n.set_text(&format!("{RULES}/GameModeDropdown/Text"), mode);
            n.set_text(&format!("{ROOT}/Play/PlayBtn/Label"), if view_only { "Close" } else { "Done" });
            n.set_active(&format!("{ROOT}/Reset"), !view_only);
            n.set_text(&format!("{MOD_SCREEN}/Content/InfoPanel/Description"), if view_only { MODS_VIEW_HINT } else { MODS_HINT });
            n.set_active(&format!("{MOD_SCREEN}/Content/InfoPanel/RemoveBtn"), !view_only);
            n.set_active(&format!("{GAME_MOD_ROW}/AddBtn"), !view_only);
        }
    }

    /// The mods grids' tiles: (included, excluded); a guest sees only the room's.
    fn mod_tiles(&self) -> (Vec<Node>, Vec<Node>) {
        let Some(proto) = self.mod_tile.as_ref() else { return Default::default() };
        let (mut inc, mut exc) = (Vec::new(), Vec::new());
        for (i, m) in self.mods.iter().enumerate() {
            let on = self.picked.contains(&m.id);
            if !on && self.view.is_some() {
                continue;
            }
            let mut t = proto.clone();
            t.name = format!("M{i}");
            t.active = true;
            t.set_text("Lbl", &m.name);
            t.set_sprite("Icon", Some(&mod_sprite(m)));
            // (ModifierSettingsButton: the add jewel while excluded, the remove one included;
            // neither on one that can't be added, nor for a guest.)
            t.set_active("AddBtn", !on && m.issue.is_none() && self.view.is_none());
            t.set_active("RemoveBtn", on && self.view.is_none());
            if m.issue.is_some() {
                t.set_img_color("BG", Color::new(0.6, 0.6, 0.6, 1.0));
                t.set_img_color("Icon", Color::new(1.0, 1.0, 1.0, 0.5));
            }
            if on { inc.push(t) } else { exc.push(t) }
        }
        (inc, exc)
    }

    fn name(&self, id: &str) -> String {
        self.loc.get(id).cloned().unwrap_or_else(|| crate::spaced(id))
    }

    /// The towers' current rules: listed ones with a max other than 0 (AddRemoveTower leaves an
    /// excluded one at max 0). An empty list is every tower, any number, and the player's own
    /// hero (ChosenPrimaryHero): at most one hero is ever included.
    fn included(&self) -> Vec<usize> {
        (0..self.towers.len()).filter(|&i| {
            let (id, _, hero) = &self.towers[i];
            if self.rules.towers.is_empty() { !hero || id == CHOSEN_HERO } else { self.rules.towers.iter().any(|t| &t.tower == id && t.max != 0) }
        }).collect()
    }
    /// (The first edit of "every tower" lists them all: towers any number, the chosen hero once.)
    fn materialize(&mut self) {
        if self.rules.towers.is_empty() {
            self.rules.towers = self.towers.iter().filter(|t| !t.2 || t.0 == CHOSEN_HERO)
                .map(|t| ChallengeTower { tower: t.0.clone(), max: if t.2 { 1 } else { -1 }, blocked: [0; 3] }).collect();
        }
    }
    fn entry(&mut self, i: usize) -> &mut ChallengeTower {
        self.materialize();
        let (id, hero) = (self.towers[i].0.clone(), self.towers[i].2);
        if !self.rules.towers.iter().any(|t| t.tower == id) {
            self.rules.towers.push(ChallengeTower { tower: id.clone(), max: if hero { 1 } else { -1 }, blocked: [0; 3] });
        }
        self.rules.towers.iter_mut().find(|t| t.tower == id).unwrap()
    }
    /// ChallengeEditor.AddRemoveTower (@0x180c80ce0): an included tower goes to Excluded with
    /// max 0 and no blocked tiers; an excluded one comes back with no blocked tiers and max -1
    /// (a hero: 1, and any other hero included goes to Excluded: one hero at most).
    fn add_remove(&mut self, i: usize) {
        let include = !self.included().contains(&i);
        let hero = self.towers[i].2;
        let e = self.entry(i);
        e.blocked = [0; 3];
        e.max = if !include { 0 } else if hero { 1 } else { -1 };
        if include && hero {
            let id = self.towers[i].0.clone();
            let heroes: Vec<String> = self.towers.iter().filter(|t| t.2 && t.0 != id).map(|t| t.0.clone()).collect();
            for t in self.rules.towers.iter_mut().filter(|t| heroes.contains(&t.tower)) {
                t.max = 0;
                t.blocked = [0; 3];
            }
        }
        // (Rules keep only the towers available: an excluded one is simply not listed; every
        // tower excluded keeps a max-0 entry so the list isn't "every tower".)
        self.rules.towers.retain(|t| t.max != 0 && !t.tower.is_empty());
        if self.rules.towers.is_empty() {
            self.rules.towers.push(ChallengeTower { tower: String::new(), max: 0, blocked: [0; 3] });
        }
    }

    fn style_tower_card(&self, t: &mut Node, id: &str, icon: Option<&str>, is_hero: bool, blocked: [u8; 3]) {
        let set = self.tower_sets.get(id).copied().unwrap_or(if is_hero { 16 } else { 1 });
        let category = match (is_hero, set) {
            (true, _) | (_, 16) => "Hero",
            (_, 2) => "Military",
            (_, 4) => "Magic",
            (_, 8) => "Support",
            _ => "Primary",
        };
        // (The strip's and restrictions' tiles carry the frame on the tile itself; the tower-select
        // TowerPrefab on its BG / GamepadBG children, the prefab's TowerContainerPrimary.)
        let frame = format!("TowerContainer{category}");
        if let Some(img) = t.img.as_mut() {
            img.sprite = Some(frame.clone());
        }
        for bg in ["BG", "GamepadBG"] {
            if t.find(bg).is_some() {
                t.set_sprite(bg, Some(&frame));
            }
        }
        t.set_sprite("Icon", icon);
        t.set_active("Icon", icon.is_some());
        // (TowerData.GetPathDisplayText(emptyStringForMax: true) @0x181406e30: nothing when no
        // tier is blocked; a hero's is empty.)
        t.set_active("PathNumber", !is_hero);
        let text = if blocked == [0; 3] { String::new() } else { format!("{}-{}-{}", 5 - blocked[0], 5 - blocked[1], 5 - blocked[2]) };
        t.set_text("PathNumber", &text);
    }

    /// The tiles of the towers in `group` (Included / Excluded grids), from the TowerPrefab.
    fn tiles(&self, n: &Node, include: bool) -> Vec<Node> {
        let Some(proto) = n.find(&format!("{ROOT}/TowerPrefab")).cloned() else { return Vec::new() };
        let chosen = n.find(&format!("{ROOT}/SelectedHeroPrefab")).cloned();
        let inc = self.included();
        (0..self.towers.len()).filter(|i| inc.contains(i) == include).map(|i| {
            let (id, icon, is_hero) = &self.towers[i];
            // (The player's chosen hero: SelectedHeroPrefab, DisplayTowers' IsChosenHero.)
            let mut t = if id == CHOSEN_HERO { chosen.clone().unwrap_or_else(|| proto.clone()) } else { proto.clone() };
            t.name = format!("T{i}");
            t.active = true;
            let max = if self.rules.towers.is_empty() { -1 } else { self.rules.towers.iter().find(|x| &x.tower == id).map_or(0, |x| x.max) };
            // DCModTowerDisplay.ShowTowerCounts / PlusClicked: an included tower's count, "∞" for
            // any number; a hero has no count and no buttons (one at most).
            let counts = include && !is_hero;
            t.set_active("TowerCountIcon", counts);
            t.set_text("TowerCountIcon/Text", &if max < 0 { "\u{221e}".to_owned() } else { max.to_string() });
            t.set_active("PlusBtn", counts);
            t.set_active("MinusBtn", counts);
            t.set_active("ExcludedIcon", !include);
            let b = self.rules.towers.iter().find(|x| &x.tower == id).map_or([0; 3], |x| x.blocked);
            if id != CHOSEN_HERO {
                self.style_tower_card(&mut t, id, icon.as_deref(), *is_hero, b);
            }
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
        let mod_tiles = if sub == Sub::Mods { Some(self.mod_tiles()) } else { None };
        let mods_title = if self.mod_row == GAME_MOD_ROW { "Mods".to_owned() } else { mods_title(&self.mods, &self.picked) };
        let view = self.view.is_some();
        // The round set button: shown while a mod added makes sets (a guest sees the host's pick).
        let options = round_set_options(&self.mods, &self.picked);
        let round_label = (!options.is_empty()).then(|| {
            let shown = rules.round_sets.last().map(|c| options.iter().find(|o| o.0 == *c).map_or(c.clone(), |o| o.1.clone()));
            format!("Rounds: {}", shown.unwrap_or_else(|| "Mode's".into()))
        });
        // The game's row: a cell for each mod added.
        let cells: Option<Vec<Node>> = self.mod_cell.as_ref().map(|proto| self.mods.iter().enumerate().filter(|(_, m)| self.picked.contains(&m.id)).map(|(i, m)| {
            let mut c = proto.clone();
            c.name = format!("C{i}");
            c.set_sprite("Icon", Some(&mod_sprite(m)));
            c.set_text("Name", &m.name);
            c.set_active("RemoveBtn", !view);
            // (A mod with settings of its own: the gear opens them for this match; the host's.)
            c.children.retain(|x| x.name != "Gear");
            if !view && !m.settings.is_empty() {
                let mut gear = Node::from_json(&serde_json::json!({"name":"Gear","active":true,
                    "rect":{"anchor_min":[0.0,1.0],"anchor_max":[0.0,1.0],"pos":[8.0,-8.0],"size":[80.0,80.0],"pivot":[0.0,1.0],"scale":[1.0,1.0]},
                    "comps":[{"type":"Image","enabled":true,"sprite":GEAR_SPRITE,"m_PreserveAspect":1}]}));
                gear.active = true;
                c.children.push(gear);
            }
            c
        }).collect());
        let mod_row = self.mod_row;
        let mods_scroll = self.mods_scroll;
        let restrict_name = self.towers.get(restricting).map(|t| self.name(&t.0)).unwrap_or_default();
        let restrict_id = self.towers.get(restricting).map(|t| t.0.clone()).unwrap_or_default();
        // The restrictions screen's towers (no heroes): the one shown is selected.
        let restrict_tiles: Vec<Node> = self.node.as_ref().and_then(|n| n.find(&format!("{RESTRICT}/TowerPrefab")).cloned()).map(|proto| inc.iter().filter(|&&i| !self.towers[i].2).map(|&i| {
            let (id, icon, is_hero) = &self.towers[i];
            let mut t = proto.clone();
            t.name = format!("R{i}");
            t.active = true;
            t.set_active("Selected", i == restricting);
            let b = rules.towers.iter().find(|x| &x.tower == id).map_or([0; 3], |x| x.blocked);
            self.style_tower_card(&mut t, id, icon.as_deref(), *is_hero, b);
            t
        }).collect()).unwrap_or_default();
        // The main screen's strip: each tower available, with its count limit and paths.
        let chosen_tile = self.node.as_ref().and_then(|n| n.find(&format!("{ROOT}/SelectedHeroPrefab")).cloned());
        let strip: Vec<Node> = self.strip_tile.as_ref().map(|proto| inc.iter().map(|&i| {
            let (id, icon, is_hero) = &self.towers[i];
            // (DisplayTowers: the chosen hero from selectedHeroDisplayPrefab, in the tile's place.)
            let mut t = match chosen_tile.clone().filter(|_| id == CHOSEN_HERO) {
                Some(mut c) => { c.rt = proto.rt.clone(); c }
                None => proto.clone(),
            };
            t.name = format!("S{i}");
            t.active = true;
            t.set_active("ExcludedIcon", false);
            let max = rules.towers.iter().find(|x| &x.tower == id).map_or(-1, |x| x.max);
            // (ChallengeEditor.DisplayTowers: the count only for a limit, max >= 0; none on a hero.)
            t.set_active("TowerCountIcon", max >= 0 && !is_hero);
            t.set_text("TowerCountIcon/Text", &max.max(0).to_string());
            let b = rules.towers.iter().find(|x| &x.tower == id).map_or([0; 3], |x| x.blocked);
            if id == CHOSEN_HERO {
                t.set_active("PlusBtn", false);
                t.set_active("MinusBtn", false);
            } else {
                self.style_tower_card(&mut t, id, icon.as_deref(), *is_hero, b);
            }
            t
        }).collect()).unwrap_or_default();
        let restrict_ups = self.tower_upgrades.get(&restrict_id).cloned().unwrap_or_default();
        let restrict_cards: [[(String, Option<String>, bool); 5]; 3] = std::array::from_fn(|k| {
            std::array::from_fn(|tier| {
                let up = restrict_ups.iter().find(|u| u.path == k && u.tier == tier);
                let label = up.map(|u| self.loc.get(&u.name).cloned().unwrap_or_else(|| u.name.clone()))
                    .unwrap_or_else(|| format!("Tier {}", tier + 1));
                let icon = up.and_then(|u| {
                    u.icon.clone().or_else(|| crate::ui::find_icon(&self.upgrade_icons, &u.name, &restrict_id, k, tier))
                });
                let mut key = [b'0'; 3];
                key[k] = b'1' + tier as u8;
                let badge = up.is_some() && self.upgrade_abilities.contains(&format!("{restrict_id}-{}", String::from_utf8_lossy(&key)));
                (label, icon, badge)
            })
        });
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
        let round_dropdown = format!("{RULES}/RoundSetDropdown");
        n.set_active(&round_dropdown, round_label.is_some());
        n.set_text(&format!("{round_dropdown}/Text"), &round_label.unwrap_or_default());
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
        n.set_text(&format!("{mod_row}/Title"), &mods_title);
        if let (Some(cells), Some(strip)) = (cells, n.find_mut(MOD_STRIP)) {
            strip.children = cells;
        }
        // A sub-screen (TowerSelect, TowerRestrictions, the modifiers' and mods' screens) opens
        // over the whole editor: ChallengeEditor.TowerSelectClicked @0x180c86af0 only sets the
        // screen active, and its Bg Lightbox dims the rules, title and buttons under it (they take
        // no input while it shows). Only the presets (ours) replace the rules panel.
        n.set_active(&format!("{ROOT}/Container/ScrollArea"), true);
        n.set_active(&format!("{ROOT}/Play"), sub != Sub::Presets);
        n.set_active(&format!("{ROOT}/Reset"), sub != Sub::Presets && !view);
        // The map panel: the map's picture and name (a guest sees the room's; only the host picks).
        n.set_text(&format!("{MAP_PANEL}/MapName"), &self.map_label);
        n.set_sprite(&format!("{MAP_PANEL}/MapMask/MapImage"), Some(self.map_sprite.as_deref().unwrap_or(CUSTOM_MAP_ICON)));
        if let Some(i) = n.find_mut(&format!("{MAP_PANEL}/MapMask/MapImage")).and_then(|x| x.img.as_mut()) { i.preserve = self.map_sprite.is_none(); }
        n.set_active(&format!("{MAP_PANEL}/MapPlus"), !view);
        n.set_active(&format!("{MAP_PANEL}/{CUSTOM_MAP_BTN}"), !view);
        n.set_active(&format!("{ROOT}/TopInfo"), sub != Sub::Presets);
        n.set_active(&format!("{ROOT}/ChallengeModifierSettings"), sub == Sub::Modifiers);
        n.set_active(MOD_SCREEN, sub == Sub::Mods);
        n.set_active(&format!("{ROOT}/{PRESETS_SCREEN}"), sub == Sub::Presets);
        n.set_active(&format!("{ROOT}/{MOD_SETTINGS_SCREEN}"), sub == Sub::ModSettings);
        // (The presets are a screen of their own: the rules panel steps aside.)
        n.set_active(&format!("{ROOT}/Container"), sub != Sub::Presets);
        n.set_text(&format!("{ROOT}/TopInfo/Title"), if sub == Sub::Presets { "Presets" } else { "Custom Rules" });
        for b in [PRESETS_BTN, PRESETS_SAVE_BTN] {
            n.set_active(&format!("{ROOT}/{b}"), sub != Sub::Presets && !view);
        }
        if let Some((inc, exc)) = mod_tiles {
            if let Some(g) = n.find_mut(&format!("{MOD_SLOTS}/IncludedSlots")) {
                g.children = inc;
            }
            if let Some(g) = n.find_mut(&format!("{MOD_SLOTS}/ExcludedSlots")) {
                g.children = exc;
            }
            if let Some(c) = n.find_mut(MOD_SLOTS) {
                c.rt.pos.y = mods_scroll;
            }
        }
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
            let base = SELECT.to_string();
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
                // Each tier's circle shows its real upgrade icon, name and ability badge, struck out when blocked.
                for u in 1..=5u8 {
                    let c = format!("{s}/Handle Slide Area/Upgrades/Upgrade ({u})/UpgradeButton");
                    let (ref label, ref icon, badge) = restrict_cards[k][(u - 1) as usize];
                    n.set_sprite(&format!("{c}/UpgradeIcon"), icon.as_deref());
                    n.set_active(&format!("{c}/UpgradeIcon"), icon.is_some());
                    if let Some(i) = n.find_mut(&format!("{c}/UpgradeIcon")).and_then(|x| x.img.as_mut()) {
                        i.preserve = true;
                    }
                    n.set_active(&format!("{c}/AbilityImage"), badge);
                    n.set_active(&format!("{c}/RestrictedIcon"), u > 5 - b[k]);
                    n.set_text(&format!("{c}/UpgradeName"), label);
                }
            }
        }
    }

    /// The match's map key, saved into a preset (set before `open`).
    pub fn set_map_key(&mut self, key: &str) {
        self.map_key = key.to_owned();
    }

    /// A map a preset applied: the screen sets it as the match's (once).
    pub fn take_map_change(&mut self) -> Option<String> {
        self.map_change.take()
    }

    fn setup_now(&self, name: String) -> crate::presets::Preset {
        let mut mods = self.picked.clone();
        mods.sort();
        crate::presets::Preset { name, rules: self.rules.clone(), map: self.map_key.clone(), mods }
    }

    fn save_presets(&mut self) {
        if let Err(e) = self.presets.save(&self.root) {
            self.ask = Some(Ask::Note(format!("The presets couldn't be saved: {e}")));
        }
    }

    /// The ids of the mods usable here and of the catalogue's.
    fn mod_ids(&self) -> (Vec<String>, Vec<String>) {
        let installed = self.mods.iter().filter(|m| m.issue.is_none()).map(|m| m.id.clone()).collect();
        let catalogue = self.catalogue.iter().flatten().map(|m| m.id.clone()).collect();
        (installed, catalogue)
    }

    /// A preset's mods that are neither installed nor in the catalogue (its row is greyed).
    fn preset_unavailable(&self, p: &crate::presets::Preset) -> bool {
        let (installed, catalogue) = self.mod_ids();
        // (Until the catalogue answers, nothing is called unavailable.)
        self.catalogue.is_some() && !crate::presets::missing(p, &installed, &catalogue).unavailable.is_empty()
    }

    /// Applies the preset `name`: its rules, its mods that are installed, and its map (the screen
    /// takes it); the mods it lacks are offered for download from the catalogue.
    fn apply_preset(&mut self, name: &str) {
        let Some(p) = self.presets.apply(name) else { return };
        self.save_presets();
        let (installed, catalogue) = self.mod_ids();
        let missing = crate::presets::missing(&p, &installed, &catalogue);
        self.rules = p.rules.clone();
        self.picked = p.mods.iter().filter(|m| installed.contains(m)).cloned().collect();
        if !p.map.is_empty() && p.map != self.map_key {
            self.map_key = p.map.clone();
            self.map_change = Some(p.map.clone());
        }
        self.sub = Sub::Main;
        self.focus = None;
        if !missing.downloadable.is_empty() {
            self.ask = Some(Ask::Download(missing.downloadable));
        } else if !missing.unavailable.is_empty() {
            let why = if self.catalogue.is_some() { "aren't installed and aren't in the mod catalogue" } else { "aren't installed (the mod catalogue couldn't be checked)" };
            self.ask = Some(Ask::Note(format!("These mods {why}: {}.", missing.unavailable.join(", "))));
        }
        // (Mods the preset wants later, once installed.)
        self.wanted = p.mods;
    }

    /// The catalogue's answers and finished installs (each added to the match as it arrives).
    fn poll_catalogue(&mut self) {
        use crate::mod_catalog::Done;
        for done in self.catalog.poll() {
            match done {
                Done::Index(Ok(index)) => self.catalogue = Some(index.mods),
                Done::Index(Err(_)) => {}
                Done::Installed(id, result) => {
                    self.installing.retain(|i| *i != id);
                    match result {
                        Ok(_) => {
                            self.mods = mod_entries(&self.root, None);
                            self.mod_icons = false;
                            if self.wanted.contains(&id) && !self.picked.contains(&id) && self.mods.iter().any(|m| m.id == id && m.issue.is_none()) { self.picked.push(id); }
                        }
                        Err(e) => self.ask = Some(Ask::Note(format!("The mod {id} couldn't be downloaded: {e}"))),
                    }
                }
                Done::Art(..) => {}
            }
        }
    }

    /// The presets list's visible height and its content's (canvas units): as tall as the rows
    /// when they fit, else a little over PRESET_ROWS rows (the cut row shows it scrolls).
    fn preset_heights(&self) -> (f32, f32) {
        let n = self.presets.list.len();
        let content = n.max(1) as f32 * PRESET_PITCH - PRESET_GAP;
        let view = if n <= PRESET_ROWS { content } else { (PRESET_ROWS as f32 + 0.45) * PRESET_PITCH - PRESET_GAP };
        (view, content)
    }

    /// The presets screen's nodes: the title; the toolbar over the panel's left edge (back arrow,
    /// New, Rename); the game's blue panel whose list (clipped, scrolled) has a row per preset: an
    /// inset box, as the editor's own fields, with the name, the summary under it, Save on the
    /// applied one and the red trash can at the right.
    fn preset_screen(&self, fonts: &crate::ui::Fonts) -> Vec<Node> {
        let Some((blue, green, _)) = &self.preset_protos else { return Vec::new() };
        let centre = vec2(0.5, 0.5);
        let image = |name: &str, sprite: &str, pos: Vec2, size: Vec2, sliced: bool, color: Color| {
            let mut n = Node::from_json(&serde_json::json!({"name": name, "active": true,
                "rect": {"anchor_min": [0.5, 0.5], "anchor_max": [0.5, 0.5], "pos": [pos.x, pos.y], "size": [size.x, size.y], "pivot": [0.5, 0.5], "scale": [1.0, 1.0]},
                "comps": [{"type": "Image", "enabled": true, "sprite": sprite, "m_Type": if sliced { 1 } else { 0 }, "m_PreserveAspect": if sliced { 0 } else { 1 }}], "children": []}));
            if let Some(i) = n.img.as_mut() { i.color = color; }
            n
        };
        // A square plate with a white icon on it (the game's Btn Square sprites).
        let plate = |name: &str, sprite: &str, icon: &str, pos: Vec2, size: f32| {
            let mut b = image(name, sprite, pos, vec2(size, size), false, WHITE);
            b.children.push(image("Icon", icon, vec2(0.0, 6.0), vec2(size * 0.58, size * 0.58), false, WHITE));
            b
        };
        let label = blue.children.first().and_then(|b| b.find("Label")).cloned();
        // A line of the game's font: left aligned at `left` (its pivot), `size` high, shrunk to
        // `max_w`.
        let line = |name: &str, s: &str, left: Vec2, size: f32, max_w: f32, color: Color| -> Option<Node> {
            let mut l = label.clone()?;
            l.name = name.into();
            let t = l.txt.as_mut()?;
            t.text = s.to_owned();
            t.auto = false;
            t.wrap = false;
            t.h = 1;
            t.margin = [0.0; 4];
            t.color = color;
            let w = fonts.line_size(&t.font, &t.shown(), size, t.spacing).x;
            let size = if w > max_w && w > 0.0 { size * max_w / w } else { size };
            t.size = size;
            place(&mut l, centre, vec2(0.0, 0.5), left, vec2(w.min(max_w) + 20.0, size * 1.4));
            Some(l)
        };
        let mut out = Vec::new();
        if let Some(mut t) = label.clone() {
            t.name = "Title".into();
            place(&mut t, centre, centre, vec2(0.0, PRESET_TOP + PRESET_BAR + 230.0), vec2(1800.0, 220.0));
            if let Some(x) = t.txt.as_mut() { x.text = "Presets".into(); x.auto = true; x.min = 24.0; x.max = 170.0; x.h = 2; x.color = WHITE; }
            out.push(t);
        }
        // The toolbar, left aligned with the panel: the back arrow (the foreground's BackBtn), New
        // (the game's green button, a plus) and Rename (blue, a pencil; faded with no preset applied).
        let panel_w = PRESET_W + 2.0 * PRESET_PAD;
        let (bar_y, bar_h) = (PRESET_TOP + 30.0 + PRESET_BAR / 2.0, PRESET_BAR);
        let mut x = -panel_w / 2.0;
        let mut back = image("Back", "BackBtn", vec2(x + bar_h / 2.0, bar_y), vec2(bar_h, bar_h), false, WHITE);
        if let Some(i) = back.img.as_mut() { i.preserve = true; }
        out.push(back);
        x += bar_h + 40.0;
        let with_icon = |proto: &Node, name: &str, text: &str, icon: &str, x: f32, w: f32| {
            let size = vec2(w, bar_h);
            let mut b = small_button(proto, name, text, vec2(x + size.x / 2.0, bar_y), size);
            if let Some(inner) = b.children.first_mut() {
                inner.children.push(Node::from_json(&serde_json::json!({"name": "Icon", "active": true,
                    "rect": {"anchor_min": [0.0, 0.5], "anchor_max": [0.0, 0.5], "pos": [80.0, 4.0], "size": [112.0, 112.0], "pivot": [0.5, 0.5], "scale": [1.0, 1.0]},
                    "comps": [{"type": "Image", "enabled": true, "sprite": icon, "m_PreserveAspect": 1}]})));
                if let Some(l) = inner.find_mut("Label") { l.rt.pos.x += 70.0; l.rt.size.x -= 170.0; }
            }
            b
        };
        out.push(with_icon(green, "New", "New", "AddMoreBtn", x, 470.0));
        x += 470.0 + 40.0;
        // (Wider: its label as big as New's.)
        let mut rename = with_icon(blue, "Rename", "Rename", "EditBtnSmall", x, 600.0);
        if self.presets.selected.is_none() { rename.alpha = 0.45; }
        out.push(rename);
        // The list's panel (the editor's own MainBGPanelBlue, Container/Background), its viewport
        // (clipped; a little inside the panel, room for the applied row's rim and tick) and the
        // rows' content, moved up by the scroll.
        let (view_h, _) = self.preset_heights();
        let panel_h = view_h + 2.0 * PRESET_PAD;
        let mut panel = image("Panel", "MainBGPanelBlue", vec2(0.0, PRESET_TOP - panel_h / 2.0), vec2(panel_w, panel_h), true, WHITE);
        let inset = 16.0;
        let (vw, vh) = (panel_w - 2.0 * inset, panel_h - 2.0 * inset);
        let mut viewport = Node::from_json(&serde_json::json!({"name": "View", "active": true,
            "rect": {"anchor_min": [0.5, 0.5], "anchor_max": [0.5, 0.5], "pos": [0.0, 0.0], "size": [vw, vh], "pivot": [0.5, 0.5], "scale": [1.0, 1.0]},
            "comps": [{"type": "RectMask2D", "enabled": true}], "children": []}));
        let mut content = Node::from_json(&serde_json::json!({"name": "Content", "active": true,
            "rect": {"anchor_min": [0.5, 0.5], "anchor_max": [0.5, 0.5], "pos": [0.0, self.presets_scroll], "size": [vw, vh], "pivot": [0.5, 0.5], "scale": [1.0, 1.0]},
            "comps": [], "children": []}));
        if self.presets.list.is_empty() {
            if let Some(mut t) = label.clone() {
                t.name = "Empty".into();
                place(&mut t, centre, centre, Vec2::ZERO, vec2(PRESET_W - 200.0, vh));
                if let Some(x) = t.txt.as_mut() { x.text = "No presets yet. New saves the current setup as one.".into(); x.auto = true; x.min = 24.0; x.max = 70.0; x.h = 2; x.wrap = true; x.color = WHITE; }
                content.children.push(t);
            }
        }
        let half = PRESET_W / 2.0;
        let (trash_x, save_x, button) = (half - 40.0 - 80.0, half - 40.0 - 80.0 - 190.0, 160.0);
        let left = -half + 70.0;
        for (k, p) in self.presets.list.iter().enumerate() {
            let y = vh / 2.0 - (PRESET_PAD - inset) - PRESET_ROW_H / 2.0 - k as f32 * PRESET_PITCH;
            let selected = self.presets.selected.as_deref() == Some(p.name.as_str());
            // The applied preset: a gold rim round its box and a tick on its corner.
            if selected {
                content.children.push(image(&format!("Rim{k}"), "SmallSquareWhiteRound", vec2(0.0, y), vec2(PRESET_W + 22.0, PRESET_ROW_H + 22.0), true, Color::new(1.0, 0.8, 0.12, 1.0)));
            }
            let mut row = image(&format!("Row{k}"), "BlueInsertPanelRound", vec2(0.0, y), vec2(PRESET_W, PRESET_ROW_H), true, WHITE);
            let right_end = save_x - button / 2.0 - 40.0;
            if let Some((_, text, refused)) = self.renaming.as_ref().filter(|r| r.0 == p.name) {
                // The name field: the editor's own input box (TowerSelect's MaxTowersInput).
                let tint = if *refused { Color::new(0.95, 0.45, 0.45, 1.0) } else { Color::new(0.5538, 0.7045, 0.8962, 1.0) };
                let field_w = (right_end - left + 30.0).min(1500.0);
                let mut field = image("NameField", "BlueInsertPanelRound", vec2(left - 30.0 + field_w / 2.0, 40.0), vec2(field_w, 124.0), true, tint);
                let caret = if (get_time() * 2.0) as i64 % 2 == 0 { "|" } else { "" };
                if let Some(mut t) = line("Text", &format!("{text}{caret}"), vec2(-field_w / 2.0 + 30.0, 0.0), 72.0, field_w - 60.0, WHITE) {
                    t.rt.size.x = field_w - 40.0;
                    field.children.push(t);
                }
                row.children.push(field);
            } else if let Some(name) = line("Name", &p.name, vec2(left, 42.0), 80.0, right_end - left, WHITE) {
                row.children.push(name);
            }
            let map = if p.map.is_empty() { "Map unchanged".to_owned() } else if let Some(code) = crate::custom_maps::code_of(&p.map) { format!("Custom Map {code}") } else { crate::spaced(&p.map) };
            let mods = match p.mods.len() { 0 => "No mods".to_owned(), 1 => "1 mod".to_owned(), n => format!("{n} mods") };
            if let Some(s) = line("Summary", &format!("{map}  -  {mods}"), vec2(left, -52.0), 50.0, right_end - left, Color::new(0.8, 0.9, 1.0, 1.0)) {
                row.children.push(s);
            }
            if selected {
                row.children.push(plate("Save", "GreenBtnSquare", "SaveIcon", vec2(save_x, 0.0), button));
            }
            row.children.push(plate("Delete", "RedBtnSquare", "TrashcanRemove", vec2(trash_x, 0.0), button));
            // (A preset whose mods can't be had: its name and summary faded, the box kept.)
            if self.preset_unavailable(p) {
                for c in row.children.iter_mut().filter(|c| c.name == "Name" || c.name == "Summary") { c.alpha = 0.5; }
            }
            content.children.push(row);
            if selected {
                content.children.push(image(&format!("Tick{k}"), "SelectedTick", vec2(-half + 8.0, y + PRESET_ROW_H / 2.0 - 8.0), vec2(96.0, 96.0), false, WHITE));
            }
        }
        viewport.children.push(content);
        panel.children.push(viewport);
        out.push(panel);
        out
    }

    /// Sub::ModSettings: the mod's settings as the Mod Manager shows them (mod_browser's
    /// `setting_rows`, in the editor's font and buttons) on the modifiers screen's panel over its
    /// dimmed Bg, each at the match's value (else the player's). Back (the foreground's BackBtn)
    /// at the panel's corner; Use My Settings (faded while the match has none) under the rows.
    fn mod_settings_screen(&self, n: &Node) -> Vec<Node> {
        let Some(m) = self.mods.get(self.setting_mod) else { return Vec::new() };
        let Some(btn) = self.preset_protos.as_ref().and_then(|p| p.0.children.first()) else { return Vec::new() };
        let Some(label) = btn.find("Label").cloned() else { return Vec::new() };
        // (The Mod Manager's button: the image with its label at `Text`.)
        let mut button = btn.clone();
        for c in &mut button.children {
            if c.name == "Label" { c.name = "Text".into(); c.rt.amin = vec2(0.5, 0.5); c.rt.amax = vec2(0.5, 0.5); c.rt.pivot = vec2(0.5, 0.5); c.rt.pos = Vec2::ZERO; }
        }
        let protos = crate::frontend::mod_browser::RowProtos { title: &label, body: &label, button: &button };
        let controls = m.settings.controls();
        let rows = protos.setting_rows(&controls, &|k| match_setting(&self.rules, m, k), WHITE);
        let (w, pad, gap) = (crate::frontend::mod_browser::SETTINGS_W + 200.0, 90.0, 24.0);
        let mut title = protos.text("Title", &format!("{} Settings", m.name), 150.0, true);
        if let Some(t) = title.txt.as_mut() { t.h = 2; t.size = 96.0; t.auto = true; t.min = 40.0; t.max = 96.0; }
        let mut hint = protos.para("Hint", "For this match only: your own settings in the Mod Manager don't change.", 46.0, 0.0);
        if let Some(t) = hint.txt.as_mut() { t.h = 2; }
        let mut use_mine = protos.button("UseMine", "Use My Settings", vec2(820.0, 170.0));
        if !self.rules.mod_settings.contains_key(&m.id) { use_mine.alpha = 0.45; }
        let mut column = vec![title, hint];
        column.extend(rows);
        column.push(use_mine);
        let h = (column.iter().map(|c| c.rt.size.y + gap).sum::<f32>() + 2.0 * pad).min(2000.0);
        let mut out = Vec::new();
        // (The sub-screens' Bg Lightbox: 0.069, 0.080, 0.088, 0.498 over the whole editor.)
        let mut dim = Node::from_json(&serde_json::json!({"name":"Bg","active":true,
            "rect":{"anchor_min":[0.0,0.0],"anchor_max":[1.0,1.0],"pos":[0.0,0.0],"size":[0.0,0.0],"pivot":[0.5,0.5],"scale":[1.0,1.5]},
            "comps":[{"type":"Image","enabled":true,"sprite":"SmallSquareWhite","color":[0.069,0.080,0.088,0.498]}]}));
        dim.active = true;
        out.push(dim);
        let mut panel = n.find(&format!("{MODS}/Content/InfoPanel")).cloned().unwrap_or_else(|| Node::from_json(&serde_json::json!({"name":"Panel","active":true})));
        panel.name = "Panel".into();
        panel.active = true;
        panel.children.clear();
        place(&mut panel, vec2(0.5, 0.5), vec2(0.5, 0.5), Vec2::ZERO, vec2(w, h));
        let centre = vec2(0.5, 0.5);
        let mut y = h / 2.0 - pad;
        for mut c in column {
            let size = c.rt.size;
            place(&mut c, centre, vec2(0.5, 1.0), vec2(0.0, y), size);
            y -= size.y + gap;
            panel.children.push(c);
        }
        let mut back = Node::from_json(&serde_json::json!({"name":"Back","active":true,
            "rect":{"anchor_min":[0.0,1.0],"anchor_max":[0.0,1.0],"pos":[-40.0,40.0],"size":[170.0,170.0],"pivot":[0.5,0.5],"scale":[1.0,1.0]},
            "comps":[{"type":"Image","enabled":true,"sprite":"BackBtn","m_PreserveAspect":1}]}));
        back.active = true;
        panel.children.push(back);
        out.push(panel);
        out
    }

    /// The popup (the game's CommonPopup) of `ask`: its answer is acted on here.
    fn draw_popup(&mut self, full: R, ctx: &mut Ctx) {
        const BASE: &str = "AnimatedObject/Layout";
        if self.ask.is_none() { return; }
        if self.popup.is_none() { self.popup = Node::load(&self.root.join("ui/prefabs/CommonPopup.json")); }
        let Some(node) = self.popup.as_mut() else { self.ask = None; return };
        if let Some(Ask::Name { text, .. }) = self.ask.as_mut() {
            while let Some(c) = get_char_pressed() {
                if !c.is_control() && text.chars().count() < 24 { text.push(c); }
            }
            if crate::text_input::backspace_repeat() { text.pop(); }
        } else {
            macroquad::input::inject::drop_characters();
        }
        let (title, body, ok, cancel) = match self.ask.as_ref() {
            Some(Ask::Name { rename, text }) => (if rename.is_some() { "Rename Preset" } else { "Save Preset" }, format!("Name:\n{text}|"), "Ok", Some("Cancel")),
            Some(Ask::Overwrite(p)) => ("Overwrite preset?", format!("A preset named {} already exists. Replace it with the current setup?", p.name), "Ok", Some("Cancel")),
            Some(Ask::Delete(name)) => ("Delete Preset", format!("Delete '{name}'? This can't be undone."), "Delete", Some("Back")),
            Some(Ask::Download(ids)) => ("Missing mods", format!("This preset uses mods you don't have: {}. Download them from the mod catalogue?", ids.join(", ")), "Download", Some("Skip")),
            Some(Ask::Note(text)) => ("Presets", text.clone(), "Ok", None),
            None => return,
        };
        node.hide_named(&["Jewel", "UserId", "GameVersion", "Cross", "Tick", "Spinner", "CashInfo"]);
        node.set_active(&format!("{BASE}/Buttons/CancelButton"), cancel.is_some());
        node.set_text(&format!("{BASE}/Banner/Title"), title);
        node.set_text(&format!("{BASE}/Body"), &body);
        node.set_text(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText"), ok);
        // (Delete is the game's red button; the popup node is reused, so the green comes back.)
        let confirm_sprite = if matches!(self.ask, Some(Ask::Delete(_))) { "RedBtnLong" } else { "GreenBtnLong" };
        node.set_sprite(&format!("{BASE}/Buttons/ConfirmButton"), Some(confirm_sprite));
        // (Its text's outline: the editor's red Reset button's black, else CommonPopup's green.)
        if let Some(t) = node.find_mut(&format!("{BASE}/Buttons/ConfirmButton/ConfirmText")).and_then(|x| x.txt.as_mut()) {
            t.style.outline = if confirm_sprite == "RedBtnLong" { Color::new(0.0, 0.0, 0.0, 1.0) } else { Color::new(0.0471, 0.2902, 0.0, 1.0) };
        }
        if let Some(c) = cancel { node.set_text(&format!("{BASE}/Buttons/CancelButton/CancelText"), c); }
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.45));
        crate::uitree::block_input(false);
        crate::controller::curtain();
        draw_tree(node, full, ctx);
        let confirm = node.clicked(&format!("{BASE}/Buttons/ConfirmButton")) || is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        let cancelled = (cancel.is_some() && node.clicked(&format!("{BASE}/Buttons/CancelButton"))) || is_key_pressed(KeyCode::Escape);
        if !confirm && !cancelled { return; }
        let Some(ask) = self.ask.take() else { return };
        if !confirm { return; }
        use crate::presets::Refused;
        match ask {
            Ask::Name { rename: None, text } => {
                let setup = self.setup_now(text.trim().to_owned());
                match self.presets.save_new(setup.clone()) {
                    Ok(()) => self.save_presets(),
                    Err(Refused::Exists) => self.ask = Some(Ask::Overwrite(setup)),
                    Err(_) => self.ask = Some(Ask::Name { rename: None, text }),
                }
            }
            Ask::Name { rename: Some(old), text } => match self.presets.rename(&old, &text) {
                Ok(()) => self.save_presets(),
                Err(Refused::Exists) => self.ask = Some(Ask::Note("A preset with that name already exists.".into())),
                Err(_) => self.ask = Some(Ask::Name { rename: Some(old), text }),
            },
            Ask::Overwrite(setup) => {
                let _ = self.presets.overwrite(setup);
                self.save_presets();
            }
            Ask::Delete(name) => {
                let _ = self.presets.delete(&name);
                self.save_presets();
            }
            Ask::Download(ids) => {
                for id in ids {
                    if let Some(entry) = self.catalogue.iter().flatten().find(|m| m.id == id).cloned() {
                        self.installing.push(id);
                        self.catalog.install(entry);
                    }
                }
            }
            Ask::Note(_) => {}
        }
    }

    /// Ends the in-place rename: the typed name is saved unless it's empty or taken; then
    /// (`keep_refused`, Enter) the field stays open marked refused, else the old name stays.
    fn commit_rename(&mut self, keep_refused: bool) {
        let Some((old, text, _)) = self.renaming.take() else { return };
        match self.presets.rename(&old, &text) {
            Ok(()) => { if text.trim() != old { self.save_presets(); } }
            Err(_) if keep_refused => self.renaming = Some((old, text, true)),
            Err(_) => {}
        }
    }

    /// The menu background the screen under the editor drew (the Custom Match screen's blurred
    /// backdrop): the presets screen shows it too. Set before `draw`.
    pub fn set_backdrop(&mut self, backdrop: Option<crate::menus::Backdrop>) {
        self.backdrop = backdrop;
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
        self.poll_catalogue();
        // The preset name being edited in place: typing, Backspace; Enter saves (an empty or taken
        // name is refused), Esc leaves it as it was.
        let mut rename_keys = false;
        if self.sub == Sub::Presets && self.ask.is_none() {
            if let Some((_, text, refused)) = self.renaming.as_mut() {
                rename_keys = true;
                while let Some(c) = get_char_pressed() {
                    if !c.is_control() && text.chars().count() < 24 { text.push(c); *refused = false; }
                }
                if crate::text_input::backspace_repeat() { text.pop(); *refused = false; }
                if is_key_pressed(KeyCode::Escape) {
                    self.renaming = None;
                } else if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    self.commit_rename(true);
                }
            }
        }
        self.bind();
        // Every screen of the editor: the menus' own background (a GameMenu over MainBGCanvas,
        // as the Custom Match screen draws it), so the screen under the editor doesn't show through;
        // without one, a snapshot of what was behind it when it opened.
        if self.backdrop.is_none() && self.blur.is_none() { self.blur = Some(crate::menus::Backdrop::capture()); }
        if let Some(b) = self.backdrop.as_ref().or(self.blur.as_ref()) { b.draw(); }
        let Some(mut node) = self.node.take() else { return None };
        let n = &mut node;
        if self.sub == Sub::Presets {
            let nodes = self.preset_screen(ctx.fonts);
            if let Some(screen) = n.find_mut(&format!("{ROOT}/{PRESETS_SCREEN}")) { screen.children = nodes; }
        }
        if self.sub == Sub::ModSettings {
            let nodes = self.mod_settings_screen(n);
            if let Some(screen) = n.find_mut(&format!("{ROOT}/{MOD_SETTINGS_SCREEN}")) { screen.children = nodes; }
        }
        // The main screen scrolls (ScrollArea): the wheel, within the content's height.
        if self.sub == Sub::Main {
            let wheel = crate::hud::wheel_notches();
            // (The last row, the mods, ends the content: Everything's own height runs on.)
            let view = n.find(VIEWPORT).map(|v| v.screen);
            let scale = n.find(MAIN).map_or(0.0, |e| if e.rt.size.y > 0.0 { e.unclipped_screen.h / e.rt.size.y } else { 0.0 });
            let last = n.find(MOD_ROW).or_else(|| n.find(&format!("{MAIN}/CollapsibleArea/ModifierSettingsDisplay"))).map(|m| m.unclipped_screen);
            let max = match (view, last) {
                (Some(v), Some(m)) if scale > 0.0 && m.h > 0.0 => (self.scroll + (m.bottom() + 40.0 * scale - v.bottom()) / scale).max(0.0),
                _ => f32::MAX,
            };
            if wheel != 0.0 {
                self.scroll -= wheel * 300.0;
            }
            self.scroll = self.scroll.clamp(0.0, max);
            if let Some(c) = n.find_mut(CONTENT) {
                c.rt.pos.y = self.scroll;
            }
        }
        // The mods grid scrolls (its ScrollRect) when it has more rows than show.
        if self.sub == Sub::Mods {
            let wheel = crate::hud::wheel_notches();
            let rows = |grid: &str| n.find(&format!("{MOD_SLOTS}/{grid}")).map_or(0, |g| g.children.len().div_ceil(2));
            let shown = n.find(&format!("{MOD_SCREEN}/Content/ScrollRect")).map_or(0.0, |r| r.rt.size.y);
            let max = (rows("ExcludedSlots").max(rows("IncludedSlots")) as f32 * SLOT_ROW - shown).max(0.0);
            if wheel != 0.0 {
                self.mods_scroll -= wheel * SLOT_ROW;
            }
            self.mods_scroll = self.mods_scroll.clamp(0.0, max);
            if let Some(c) = n.find_mut(MOD_SLOTS) {
                c.rt.pos.y = self.mods_scroll;
            }
        }
        // The mods' own icons (as the Mods page's).
        if !self.mod_icons {
            self.mod_icons = true;
            for m in &self.mods {
                if let Some(path) = &m.icon {
                    ctx.sprites.register_file(&format!("coop-mods/{}/icon", m.id), path, MOD_ICON);
                }
            }
        }
        crate::uitree::block_input(false);
        draw_tree(n, full, ctx);
        // (A click the popup answered doesn't reach the editor under it.)
        let asking = self.ask.is_some();
        self.draw_popup(full, ctx);
        if self.sub == Sub::Presets && !asking {
            // The list scrolls: the wheel, or a drag on it (canvas units: screen px / ctx.scale).
            let wheel = crate::hud::wheel_notches();
            if wheel != 0.0 { self.presets_scroll -= wheel * PRESET_PITCH; }
            let y = mouse_position().1;
            if let Some((y0, s0, moved, _)) = self.preset_drag.as_mut() {
                if (y - *y0).abs() > 12.0 { *moved = true; }
                if *moved && ctx.scale > 0.0 { self.presets_scroll = *s0 - (y - *y0) / ctx.scale; }
            }
            if !is_mouse_button_down(MouseButton::Left) {
                if let Some((_, _, false, Some(name))) = self.preset_drag.take() { self.apply_preset(&name); }
            }
            let (view, content) = self.preset_heights();
            self.presets_scroll = self.presets_scroll.clamp(0.0, (content - view).max(0.0));
        }
        let (mx, my) = mouse_position();
        let at = vec2(mx, my);
        let hit = |n: &Node, p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        let main_view = n.in_view(VIEWPORT, at);
        let click = is_mouse_button_pressed(MouseButton::Left) && !asking;
        // The modifiers' info panel names the one under the pointer.
        if self.sub == Sub::Modifiers {
            let slots = format!("{MODS}/Content/ScrollRect/Content");
            let hovered = MODIFIERS.iter().find(|(m, _)| hit(n, &format!("{slots}/ExcludedSlots/{m}")) || hit(n, &format!("{slots}/IncludedSlots/{m}")));
            n.set_text(&format!("{MODS}/Content/InfoPanel/Title"), hovered.map_or("Modifiers", |m| m.1));
        }
        // The mods' info panel: the one under the pointer, what it does (or why it can't be
        // added).
        if self.sub == Sub::Mods {
            let hovered = (0..self.mods.len()).find(|i| hit(n, &format!("{MOD_SLOTS}/ExcludedSlots/M{i}")) || hit(n, &format!("{MOD_SLOTS}/IncludedSlots/M{i}")));
            let hint = if self.view.is_some() { MODS_VIEW_HINT } else { MODS_HINT };
            let (title, text) = hovered.map(|i| &self.mods[i]).map_or(("Mods".to_owned(), hint.to_owned()), |m| (m.name.clone(), m.issue.clone().unwrap_or_else(|| m.description.clone())));
            n.set_text(&format!("{MOD_SCREEN}/Content/InfoPanel/Title"), &title);
            n.set_text(&format!("{MOD_SCREEN}/Content/InfoPanel/Description"), &text);
        }
        // Sliders: drag along the bar; arrows one step; the default button 100 %.
        if self.sub == Sub::Main {
            if !is_mouse_button_down(MouseButton::Left) {
                self.drag = None;
            }
            for (i, (panel, lo, hi)) in SLIDER_RANGES.iter().enumerate() {
                let s = format!("{SLIDERS}/{panel}");
                if main_view {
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
                    let clicked_input = if main_view {
                        INPUTS.iter().position(|(p, _)| hit(n, &format!("{RULES}/{p}")))
                            .or_else(|| (self.rules.special != 0 && hit(n, SPECIAL_INPUT)).then_some(5))
                    } else {
                        None
                    };
                    if clicked_input != before {
                        self.commit_focus();
                    }
                    if let Some(i) = clicked_input {
                        if before != Some(i) {
                            let v = input_get(&self.rules, i);
                            self.focus = Some((i, if v < 0 { String::new() } else { v.to_string() }));
                        }
                    } else if main_view && hit(n, &format!("{RULES}/SpecialConditionsDropdown")) {
                        self.rules.special = (self.rules.special + 1) % SPECIAL.len() as u8;
                        if self.rules.special == 0 {
                            self.rules.special_amount = -1;
                        }
                    } else if main_view && !round_set_options(&self.mods, &self.picked).is_empty() && hit(n, &format!("{RULES}/RoundSetDropdown")) {
                        let options = round_set_options(&self.mods, &self.picked);
                        self.rules.round_sets = next_round_set(self.rules.round_sets.last(), &options).into_iter().collect();
                    } else if main_view && hit(n, &format!("{MAIN}/CollapsibleArea/ModifierSettingsDisplay/EditBtn")) {
                        self.sub = Sub::Modifiers;
                    } else if self.view.is_none() && hit(n, &format!("{ROOT}/{PRESETS_BTN}")) {
                        self.commit_focus();
                        self.sub = Sub::Presets;
                    } else if self.view.is_none() && hit(n, &format!("{ROOT}/{PRESETS_SAVE_BTN}")) {
                        // Save: into the applied preset, or a new one named first.
                        self.commit_focus();
                        let (rules, map, mods) = (self.rules.clone(), self.map_key.clone(), { let mut m = self.picked.clone(); m.sort(); m });
                        // (A selected preset that's gone is unselected: name a new one instead.)
                        if self.presets.selected.is_some() && self.presets.update_selected(rules, map, mods).is_ok() {
                            self.save_presets();
                        } else {
                            self.ask = Some(Ask::Name { rename: None, text: String::new() });
                        }
                    } else if main_view && (hit(n, &format!("{}/EditBtn", self.mod_row)) || hit(n, &format!("{}/AddBtn", self.mod_row))) {
                        self.sub = Sub::Mods;
                    } else if let Some(i) = (main_view && self.view.is_none()).then(|| (0..self.mods.len()).find(|i| hit(n, &format!("{MOD_STRIP}/C{i}/Gear")))).flatten() {
                        self.commit_focus();
                        self.setting_mod = i;
                        self.sub = Sub::ModSettings;
                    } else if let Some(i) = main_view.then(|| (0..self.mods.len()).find(|i| hit(n, &format!("{MOD_STRIP}/C{i}/RemoveBtn")))).flatten() {
                        let id = self.mods[i].id.clone();
                        self.picked.retain(|p| *p != id);
                    } else if main_view && hit(n, &format!("{MAIN}/CollapsibleArea/Towers/TowerScrollRect/AddMonkeyButton")) {
                        self.sub = Sub::Towers;
                    } else if main_view && hit(n, &format!("{MAIN}/CollapsibleArea/Towers/TowerScrollRect/AddRestrictionsButton")) {
                        // (On a tower still available.)
                        let inc = self.included();
                        if !inc.contains(&self.restricting) || self.towers.get(self.restricting).is_some_and(|t| t.2) {
                            self.restricting = inc.iter().copied().find(|&i| !self.towers[i].2).unwrap_or(self.restricting);
                        }
                        self.sub = Sub::Restrictions;
                    } else if hit(n, &format!("{ROOT}/Reset/ClearBtn")) {
                        self.rules = Challenge::default();
                        self.picked.clear();
                    } else if main_view && self.view.is_none() && (hit(n, &format!("{MAP_PANEL}/MapMask")) || hit(n, &format!("{MAP_PANEL}/{CUSTOM_MAP_BTN}"))) {
                        let custom = hit(n, &format!("{MAP_PANEL}/{CUSTOM_MAP_BTN}"));
                        self.commit_focus();
                        let mut mods = self.picked.clone();
                        mods.sort();
                        closed = Some(Closed::Map { rules: self.rules.clone(), mods, custom });
                    } else if hit(n, &format!("{ROOT}/Play/PlayBtn")) {
                        self.commit_focus();
                        let mut mods = self.picked.clone();
                        mods.sort();
                        closed = Some(Closed::Done(self.rules.clone(), mods));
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
                Sub::Presets => {
                    let screen = format!("{ROOT}/{PRESETS_SCREEN}");
                    let view = format!("{screen}/Panel/View");
                    let in_list = n.in_view(&view, at) && hit(n, &view);
                    let names: Vec<String> = self.presets.list.iter().map(|p| p.name.clone()).collect();
                    let row = |k: usize, part: &str| format!("{view}/Content/Row{k}{part}");
                    let row_hit = |part: &str| if in_list { names.iter().enumerate().find(|(k, _)| hit(n, &row(*k, part))).map(|(_, s)| s.clone()) } else { None };
                    if self.renaming.is_some() {
                        // A click off the name field saves it (a refused name is left as it was).
                        let field = row_hit("/NameField").is_some_and(|s| self.renaming.as_ref().is_some_and(|r| r.0 == s));
                        if !field { self.commit_rename(false); }
                    } else if hit(n, &format!("{screen}/New")) {
                        self.ask = Some(Ask::Name { rename: None, text: String::new() });
                    } else if hit(n, &format!("{screen}/Back")) {
                        self.sub = Sub::Main;
                    } else if hit(n, &format!("{screen}/Rename")) {
                        // Rename: the applied preset's name, in place (scrolled into view).
                        if let Some(name) = self.presets.selected.clone() {
                            if let Some(k) = names.iter().position(|s| *s == name) {
                                let (view_h, _) = self.preset_heights();
                                let top = k as f32 * PRESET_PITCH;
                                self.presets_scroll = self.presets_scroll.clamp((top + PRESET_ROW_H - view_h).max(0.0), top);
                            }
                            self.renaming = Some((name.clone(), name, false));
                        }
                    } else if let Some(name) = row_hit("/Delete") {
                        self.ask = Some(Ask::Delete(name));
                    } else if row_hit("/Save").is_some() {
                        // Save (the applied preset's): the current setup written into it.
                        let (rules, map, mods) = (self.rules.clone(), self.map_key.clone(), { let mut m = self.picked.clone(); m.sort(); m });
                        let _ = self.presets.update_selected(rules, map, mods);
                        self.save_presets();
                    } else if in_list {
                        // A press on the list: a drag scrolls it; let go without moving, the row's preset applies.
                        self.preset_drag = Some((at.y, self.presets_scroll, false, row_hit("")));
                    }
                }
                Sub::Mods => {
                    let mods_view = n.in_view(&format!("{MOD_SCREEN}/Content/ScrollRect"), at);
                    let i = mods_view.then(|| (0..self.mods.len()).find(|i| hit(n, &format!("{MOD_SLOTS}/ExcludedSlots/M{i}")) || hit(n, &format!("{MOD_SLOTS}/IncludedSlots/M{i}")))).flatten();
                    if let Some(i) = i {
                        let m = &self.mods[i];
                        if let Some(at) = self.picked.iter().position(|id| *id == m.id) {
                            self.picked.remove(at);
                        } else if m.issue.is_none() {
                            self.picked.push(m.id.clone());
                        }
                    } else if hit(n, &format!("{MOD_SCREEN}/Content/InfoPanel/RemoveBtn")) {
                        self.picked.clear();
                    } else if !hit(n, &format!("{MOD_SCREEN}/Content")) {
                        self.sub = Sub::Main;
                    }
                }
                Sub::ModSettings => {
                    // - / + move the match's copy of a value; Use My Settings drops the match's
                    // values; Back or a click outside the panel returns to the rules.
                    let base = format!("{ROOT}/{MOD_SETTINGS_SCREEN}/Panel");
                    match self.mods.get(self.setting_mod).cloned() {
                        Some(m) if self.view.is_none() => {
                            let step = m.settings.controls().into_iter().find_map(|(key, _, _)| {
                                [("Minus", -1.0), ("Plus", 1.0)].into_iter().find(|(b, _)| hit(n, &format!("{base}/{key}/{b}"))).map(|(_, d)| (key, d))
                            });
                            if let Some((key, d)) = step {
                                step_match_setting(&mut self.rules, &m, &key, d);
                            } else if hit(n, &format!("{base}/UseMine")) {
                                self.rules.mod_settings.remove(&m.id);
                            } else if hit(n, &format!("{base}/Back")) || !hit(n, &base) {
                                self.sub = Sub::Main;
                            }
                        }
                        _ => self.sub = Sub::Main,
                    }
                }
                Sub::Towers => {
                    let base = SELECT;
                    let inc = self.included();
                    let inc_view = n.in_view(&format!("{base}/IncludedBg/ScrollRect/Viewport"), at);
                    let exc_view = n.in_view(&format!("{base}/ExcludedBg/ScrollRect/Viewport"), at);
                    let tile = (0..self.towers.len()).find(|i| {
                        let (view, grid) = if inc.contains(i) {
                            (inc_view, "IncludedBg/ScrollRect/Viewport/Content/IncludedTowers")
                        } else {
                            (exc_view, "ExcludedBg/ScrollRect/Viewport/Content/ExcludedTowers")
                        };
                        view && hit(n, &format!("{base}/{grid}/T{i}"))
                    });
                    let grid_of = |i: usize| if inc.contains(&i) { "IncludedBg/ScrollRect/Viewport/Content/IncludedTowers" } else { "ExcludedBg/ScrollRect/Viewport/Content/ExcludedTowers" };
                    if hit(n, &format!("{base}/MaxMonkeysBanner/MaxTowersInput")) {
                        let v = self.rules.max_towers;
                        self.focus = Some((6, if v < 1 { String::new() } else { v.to_string() }));
                    } else if let Some(i) = tile {
                        self.commit_focus();
                        let g = grid_of(i);
                        let path = format!("{base}/{g}/T{i}");
                        if inc.contains(&i) && !self.towers[i].2 && hit(n, &format!("{path}/PlusBtn")) {
                            let e = self.entry(i);
                            e.max = if e.max < 0 { 1 } else { (e.max + 1).min(99) };
                        } else if inc.contains(&i) && !self.towers[i].2 && hit(n, &format!("{path}/MinusBtn")) {
                            let e = self.entry(i);
                            e.max = if e.max <= 1 { -1 } else { e.max - 1 };
                        } else if inc.contains(&i) && !self.towers[i].2 && is_key_down(KeyCode::LeftShift) {
                            // (Shift-click: its path limits.)
                            self.restricting = i;
                            self.sub = Sub::Restrictions;
                        } else {
                            self.add_remove(i);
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
        if is_key_pressed(KeyCode::Escape) && !asking && !rename_keys {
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
            self.picked = self.view_mods.clone().unwrap_or_default();
            if matches!(closed, Some(Closed::Done(..) | Closed::Map { .. })) {
                closed = Some(Closed::Cancel);
            }
        }
        if closed.is_some() {
            self.open = false;
            self.blur = None;
            // (An empty "keep one out" marker is no tower.)
            if let Some(Closed::Done(c, _) | Closed::Map { rules: c, .. }) = closed.as_mut() {
                // (A round set whose mod was taken out of the match isn't kept, nor its settings.)
                let options = round_set_options(&self.mods, &self.picked);
                c.round_sets.retain(|s| options.iter().any(|o| o.0 == *s));
                c.mod_settings.retain(|id, _| self.picked.contains(id));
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
    fn a_matchs_mod_setting_edits_change_only_the_challenges_copy_and_round_trip() {
        let control = |min: f64, max: f64, default: f64| serde_json::from_value::<crate::modding::NumberSetting>(
            serde_json::json!({"min": min, "max": max, "step": 1.0, "default": default, "label": "Max tiers"})).unwrap();
        let m = ModEntry { id: "ultimate-crosspathing".into(), name: "Crosspathing".into(), description: String::new(), icon: None, issue: None, round_sets: Vec::new(),
            settings: crate::modding::SandboxSettings { custom: [("max_tiers".to_owned(), control(5.0, 15.0, 7.0))].into(), ..Default::default() },
            values: [("max_tiers".to_owned(), 12.0)].into() };
        let players = m.clone();
        let mut rules = Challenge::default();
        assert_eq!(match_setting(&rules, &m, "max_tiers"), Some(12.0), "no match value: the player's");
        step_match_setting(&mut rules, &m, "max_tiers", -1.0);
        step_match_setting(&mut rules, &m, "max_tiers", -1.0);
        assert_eq!(rules.mod_settings[&m.id]["max_tiers"], 10.0);
        assert_eq!(m, players, "the player's own values are untouched");
        // (At the control's end nothing changes; an unknown key is ignored.)
        let mut top = Challenge::default();
        top.mod_settings.insert(m.id.clone(), [("max_tiers".to_owned(), 15.0)].into());
        step_match_setting(&mut top, &m, "max_tiers", 1.0);
        step_match_setting(&mut top, &m, "nope", 1.0);
        assert_eq!(top.mod_settings[&m.id], [("max_tiers".to_owned(), 15.0)].into());
        // The copy survives the match's / room's file and the co-op message.
        let back: Challenge = serde_json::from_str(&serde_json::to_string(&rules).unwrap()).unwrap();
        assert_eq!(back.mod_settings, rules.mod_settings);
        assert_eq!(match_setting(&back, &m, "max_tiers"), Some(10.0));
        assert!(back.valid());
    }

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
    fn mods_row_names_the_mods_added() {
        let entry = |id: &str, name: &str| ModEntry { id: id.into(), name: name.into(), description: String::new(), icon: None, issue: None, round_sets: Vec::new(), settings: Default::default(), values: Default::default() };
        let mods = [entry("a", "Alpha"), entry("b", "Beta")];
        assert_eq!(mods_title(&mods, &[]), "Mods Included: none");
        assert_eq!(mods_title(&mods, &["b".into(), "a".into()]), "Mods Included: Alpha, Beta");
        assert_eq!(mod_sprite(&mods[0]), MOD_ICON);
    }

    #[test]
    fn round_set_button_cycles_the_sets_of_the_mods_added() {
        let mk = |id: &str, name: &str, sets: &[&str]| ModEntry { id: id.into(), name: name.into(), description: String::new(), icon: None, issue: None, round_sets: sets.iter().map(|s| s.to_string()).collect(), settings: Default::default(), values: Default::default() };
        let mods = [mk("a", "Alpha", &["mod_rs_1"]), mk("b", "Beta", &["x", "bad id", "y"]), mk("c", "Gamma", &["z"])];
        assert!(round_set_options(&mods, &[]).is_empty());
        let o = round_set_options(&mods, &["a".into(), "b".into()]);
        assert_eq!(o, vec![("mod_rs_1".into(), "Alpha".into()), ("x".into(), "Beta / x".into()), ("y".into(), "Beta / y".into())]);
        let mut cur: Option<String> = None;
        let mut seen = Vec::new();
        for _ in 0..4 {
            cur = next_round_set(cur.as_ref(), &o);
            seen.push(cur.clone());
        }
        assert_eq!(seen, vec![Some("mod_rs_1".into()), Some("x".into()), Some("y".into()), None]);
        assert_eq!(next_round_set(Some(&"gone".to_string()), &o), None);
        let c = Challenge { round_sets: seen[1].iter().cloned().collect(), ..Default::default() };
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

    #[test]
    fn tower_cards_use_category_frames_hide_hero_paths_and_bind_restriction_icons() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("ui/prefabs/ChallengeEditor.json").exists() { return; }
        let mut ed = ChallengeEditor::load(&root, crate::menus::load_loc(&root.join("text/English.xml")));
        let t = |id: &str, max: i32| ChallengeTower { tower: id.into(), max, blocked: [0; 3] };
        ed.open(
            Challenge { towers: vec![t("Geraldo", 1), t("DartMonkey", -1), t("SniperMonkey", -1), t("BananaFarm", -1)], ..Default::default() },
            false,
            "Medium",
            "Standard",
            vec![
                ("Geraldo".into(), Some("GeraldoIcon".into()), true),
                ("DartMonkey".into(), Some("DartMonkeyIcon".into()), false),
                ("SniperMonkey".into(), Some("SniperMonkeyIcon".into()), false),
                ("BananaFarm".into(), Some("BananaFarmIcon".into()), false),
            ],
            Vec::new(),
            Vec::new(),
        );
        ed.sub = Sub::Restrictions;
        ed.bind();
        let n = ed.node.as_ref().unwrap();
        let strip = n.find(STRIP).unwrap();
        let s0 = strip.find("S0").unwrap();
        assert_eq!(s0.img.as_ref().and_then(|i| i.sprite.as_deref()), Some("TowerContainerHero"));
        assert!(!s0.find("PathNumber").unwrap().active, "hero card must hide 5-5-5 PathNumber");
        assert_eq!(strip.find("S1").unwrap().img.as_ref().and_then(|i| i.sprite.as_deref()), Some("TowerContainerPrimary"));
        assert_eq!(strip.find("S2").unwrap().img.as_ref().and_then(|i| i.sprite.as_deref()), Some("TowerContainerMilitary"));
        assert_eq!(strip.find("S3").unwrap().img.as_ref().and_then(|i| i.sprite.as_deref()), Some("TowerContainerSupport"));
        let u1 = n.find(&format!("{RESTRICT}/Paths/Path 1/Handle Slide Area/Upgrades/Upgrade (1)/UpgradeButton")).unwrap();
        assert!(u1.find("UpgradeIcon").unwrap().active, "restriction upgrade icon must be bound");
        assert!(u1.find("UpgradeIcon").unwrap().img.as_ref().and_then(|i| i.sprite.as_deref()).is_some());
    }

    fn towers_editor() -> ChallengeEditor {
        let mut ed = ChallengeEditor::load(Path::new("."), HashMap::new());
        ed.open(Challenge::default(), false, "Medium", "Standard", vec![
            ("DartMonkey".into(), None, false), ("TackShooter".into(), None, false),
            (CHOSEN_HERO.into(), None, true), ("Quincy".into(), None, true), ("Adora".into(), None, true),
        ], Vec::new(), Vec::new());
        ed
    }

    #[test]
    fn removing_a_tower_takes_it_out_of_the_rules() {
        // (AddRemoveTower: excluded, max 0, no blocked tiers; back in: any number.)
        let mut ed = towers_editor();
        assert_eq!(ed.included(), vec![0, 1, 2], "every tower and the chosen hero by default");
        ed.entry(1).blocked = [1, 0, 0];
        ed.add_remove(1);
        assert!(!ed.included().contains(&1));
        assert!(ed.rules.towers.iter().all(|t| t.tower != "TackShooter"), "an excluded tower isn't listed: not buyable");
        ed.add_remove(1);
        let e = ed.rules.towers.iter().find(|t| t.tower == "TackShooter").unwrap();
        assert_eq!((e.max, e.blocked), (-1, [0; 3]));
        // Every tower out: still not "every tower".
        for i in ed.included() { ed.add_remove(i); }
        assert!(ed.included().is_empty() && !ed.rules.towers.is_empty() && ed.rules.towers.iter().all(|t| t.max == 0));
    }

    #[test]
    fn one_hero_at_most_with_no_count() {
        let mut ed = towers_editor();
        ed.add_remove(3);
        assert_eq!(ed.included(), vec![0, 1, 3], "adding Quincy excludes the chosen hero");
        assert_eq!(ed.rules.towers.iter().find(|t| t.tower == "Quincy").unwrap().max, 1);
        ed.add_remove(4);
        assert_eq!(ed.included(), vec![0, 1, 4], "one hero at most");
        assert!(ed.rules.towers.iter().filter(|t| ["Quincy", "Adora", CHOSEN_HERO].contains(&t.tower.as_str())).count() == 1);
    }

    #[test]
    fn tower_counts_follow_plus_and_minus() {
        // (DCModTowerDisplay.PlusClicked / MinusClicked: -1 ("∞") <-> 1..99.)
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("ui/prefabs/ChallengeEditor.json").exists() { return; }
        let mut ed = ChallengeEditor::load(&root, HashMap::new());
        ed.open(Challenge::default(), false, "Medium", "Standard", vec![("DartMonkey".into(), None, false), ("Quincy".into(), None, true)], Vec::new(), Vec::new());
        ed.add_remove(1);
        ed.sub = Sub::Towers;
        ed.bind();
        let n = ed.node.as_ref().unwrap();
        let grid = format!("{SELECT}/IncludedBg/ScrollRect/Viewport/Content/IncludedTowers");
        let dart = n.find(&format!("{grid}/T0")).unwrap();
        assert!(dart.find("TowerCountIcon").unwrap().active && dart.find("PlusBtn").unwrap().active);
        assert_eq!(dart.find("TowerCountIcon/Text").unwrap().txt.as_ref().map(|t| t.text.as_str()), Some("\u{221e}"));
        assert_eq!(dart.find("PathNumber").unwrap().txt.as_ref().map(|t| t.text.as_str()), Some(""), "no blocked tiers: no path text");
        let hero = n.find(&format!("{grid}/T1")).unwrap();
        assert!(!hero.find("TowerCountIcon").unwrap().active && !hero.find("PlusBtn").unwrap().active, "a hero has no count");
    }

    #[test]
    fn tower_lists_clip_to_viewport_while_keeping_layout_structure() {
        let mk = |name: &str| Node::from_json(&serde_json::json!({"name": name, "active": true}));
        let mut leaf = mk("SpecialConditionsDropdown");
        leaf.screen = Rect::new(20.0, 20.0, 80.0, 40.0);
        let mut n = ["Canvas", "ChallengeEditor", "Container", "ScrollArea", "Viewport", "Content", "Everything", "TopArea", "GameModeRules"]
            .iter().rev().fold(leaf, |child, &name| {
                let mut p = mk(name);
                p.children.push(child);
                p
            });
        let mut root = mk("Scene");
        root.children.push(n);
        n = root;
        n.find_mut(VIEWPORT).unwrap().screen = Rect::new(0.0, 100.0, 500.0, 300.0);
        let at = vec2(40.0, 30.0);
        let hit = |n: &Node, p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        assert!(!n.in_view(VIEWPORT, at));
        assert!(hit(&n, &format!("{RULES}/SpecialConditionsDropdown")));
    }
}

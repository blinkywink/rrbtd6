//! RustTD6's Mod Editor, built from BTD6 58.0's own Creator Hub screens (docs/dev/MOD_EDITOR.md):
//! the mod's page (ModPackageView: name, description, what it edits, Edit Mod, Save, Delete), the
//! editor's frame (GameEditorEntityView: Home, Mod List, the title, Reset, Save), the entity
//! browser (ComponentGameView: Monkeys / Bloons / Monkey Knowledge / Powers, their filters and a
//! search), the entity view (ComponentTowerView: the portrait and upgrade paths, the Stats
//! sliders, the Properties tags, a tab per weapon / ability with its parameters and the
//! ready-made Effects), the value editor (ParameterEditorPanel: Mod OP Set / Add / Mul, Link type
//! Cascade All / Direct / Isolate, the original value and the result) and the side panel
//! (ModEditorSidePanel: this mod's changes, and what the importer made of them).
//!
//! Changes are BTD6's rules and patches (mod_package.rs); Save writes the package to
//! <install>/mods_btd6_created/<id>.json and runs the import (official_mods.py), so the mod lists,
//! switches on and travels to co-op like any other. Not in this phase: custom models, painting
//! models, the Icon Studio, new towers / round sets, Logic rules.
use crate::mod_package::{self as pkg, Amount, Catalog, Change, Draft, Entity, Family, Field, Kind, Op, Reach, Target, Tier};
use crate::uitree::{draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MP: &str = "ModPackageView/Panel";
const TOP: &str = "GameEditorEntityView/BG/TopInfo";
const COMP: &str = "GameEditorEntityView/BG/ComponentView";
const CRUMBS: &str = "GameEditorEntityView/BG/ScrollBreadcrumbs";
const SIDE: &str = "GameEditorEntityView/BG/SidePanelRoot/ModEditorSidePanel";
const SIDE_LIST: &str = "GameEditorEntityView/BG/SidePanelRoot/ModEditorSidePanel/ScrollRect/Viewport/ModListContent";
const PARAM: &str = "GameEditorEntityView/BG/ParameterEditRoot/ParameterEditorPanel";
const PV: &str = "GameEditorEntityView/BG/ParameterEditRoot/ParameterEditorPanel/Panel/Editor/ParameterEditor";
const PT: &str = "GameEditorEntityView/BG/ParameterEditRoot/ParameterEditorPanel/Panel/Editor/ParameterEditorToggle";
/// The Linked changes panel (ParameterModListPanel): every change that lands on the open field.
const LP: &str = "GameEditorEntityView/BG/OverlayRoot/ParameterModListPanel";
const LLIST: &str = "GameEditorEntityView/BG/OverlayRoot/ParameterModListPanel/Panel/ScrollRect/Viewport/ListContent";
const LSEL: &str = "GameEditorEntityView/BG/OverlayRoot/ParameterModListPanel/Panel/SelectedParameterTemplate";
const RAIL: &str = "GameEditorEntityView/BG/ComponentView/ComponentGameView/Panel/Layout/RailScroll/Mask/Layout";
const GSCROLL: &str = "GameEditorEntityView/BG/ComponentView/ComponentGameView/Panel/Layout/Content/ScrollRect";
const GLIST: &str = "GameEditorEntityView/BG/ComponentView/ComponentGameView/Panel/Layout/Content/ScrollRect/Viewport/ContentLayout";
// The entity view in ComponentView is named "Entity" whichever prefab it is (ComponentTowerView,
// or ComponentBloonView for a bloon): both keep the edits column at the same place.
const TV: &str = "GameEditorEntityView/BG/ComponentView/Entity/ModEditor/Container";
const LEFT: &str = "GameEditorEntityView/BG/ComponentView/Entity/ModEditor/Container/ModDisplay/Mask/GameAssetContent";
const EDITS: &str = "GameEditorEntityView/BG/ComponentView/Entity/ModEditor/Container/ScrollRect/Mask/EditsContainer";
/// ComponentBloonView's left side (BloonComponentView: name, variant label, icon, variants).
const BLEFT: &str = "GameEditorEntityView/BG/ComponentView/Entity/ModEditor/Container/ModDisplay/ModDisplay";
/// BloonViewModel..cctor's trait combinations (regrow, fortified, camo) in its order; an option
/// is offered when BaseType + "Regrow"? + "Fortified"? + "Camo"? is a bloon of the game model
/// (RebuildVariantOptions @0x1806d8a50, VERIFIED-DECOMP; the last two entries of the 8 are
/// past the part of the .cctor read, taken as the remaining combinations).
const TRAIT_VARIANTS: [(bool, bool, bool); 8] = [(false, false, false), (true, false, false), (false, true, false), (false, false, true),
    (true, true, false), (true, false, true), (false, true, true), (true, true, true)];
const STATUS: &str = "Status";
/// ComponentRoundSetView's container (as the entity view).
const RV: &str = "GameEditorEntityView/BG/ComponentView/Entity/Container";
/// A mod or entity without its own icon: the Mods page's (mod_browser.rs).
const MOD_ICON: &str = "MainMenuUiAtlas/EditChallengeIcon";

/// The entity browser's rail: node, title, kind.
const RAILS: [(&str, &str, Rail); 5] = [("RailRoundBtn", "Rounds", Rail::Rounds), ("RailMonkeyBtn", "Monkeys", Rail::Monkeys), ("RailBloonBtn", "Bloons", Rail::Bloons),
    ("RailKnowledgeBtn", "Monkey Knowledge", Rail::Knowledge), ("RailPowerBtn", "Powers", Rail::Powers)];
/// Tower sets (TowerSet flags) and Monkey Knowledge categories, as the browser's filters.
const TOWER_SETS: [(&str, i64); 5] = [("Primary", 1), ("Military", 2), ("Magic", 4), ("Support", 8), ("Heroes", 16)];
const KNOWLEDGE_SETS: [&str; 6] = ["Primary", "Military", "Magic", "Support", "Heroes", "Powers"];
/// A seed's ModEditor label key (EffectLabels.ForSeed's names in the 58.0 localization).
const SEED_LABELS: [(&str, &str); 28] = [
    ("homing", "Homing"), ("slow", "SlowDown"), ("freeze", "Freeze"), ("knockback", "Knockback"), ("pushBack", "PushBack"),
    ("bounce", "BounceBetweenBloons"), ("wind", "BlowBack"), ("pierceRegen", "PierceRegen"), ("reHit", "HitBloonsAgain"),
    ("acidPool", "Acid Pool"), ("cleanse", "Cleanse"), ("dot", "DamageOverTime"), ("cash", "CashOnHit"), ("cashOnPop", "CashOnPop"),
    ("extraDamage.moab", "ExtraDamageVsMOABs"), ("extraDamage.ceramic", "ExtraDamageVsCeramics"),
    ("extraDamage.fortified", "ExtraDamageVsFortified"), ("extraDamage.camo", "ExtraDamageVsCamo"), ("extraDamage.lead", "ExtraDamageVsLead"),
    ("burst", "BurstFire"), ("crit", "Critical Hits"), ("spread", "RandomSpread"),
    ("emission.single", "SingleShot"), ("emission.aimed", "AimedShot"), ("emission.arc", "Arc"), ("emission.randomArc", "RandomArc"),
    ("emission.parallel", "Parallel"), ("emission.random", "Random Emission"),
];
/// A decoded emission type and the seed that builds it (what the weapon's emission is now).
const EMISSION_TYPES: [(&str, &str); 6] = [("SingleEmissionModel", "emission.single"), ("SingleEmmisionTowardsTargetModel", "emission.aimed"),
    ("ArcEmissionModel", "emission.arc"), ("RandomArcEmissionModel", "emission.randomArc"), ("ParallelEmissionModel", "emission.parallel"),
    ("RandomEmissionModel", "emission.random")];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Rail { Monkeys, Bloons, Knowledge, Powers, Rounds }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View { Manifest, Browse, Entity }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Focus { Name, Description, Search, Value, Rename }

/// What closing the editor did.
pub enum Closed {
    /// Closed (saved or left as it was).
    Done,
    /// Deleted the saved created mod (with any imported mod folder IDs removed).
    Deleted(Vec<String>),
}

/// An entity open in the entity view.
#[derive(Clone)]
enum Sel {
    Tower { family: Family, tier: usize },
    Simple { kind: Kind, entity: Entity },
}

/// A round's bloon group (game.json rounds).
#[derive(Clone, Debug, serde::Deserialize)]
struct RoundGroup {
    bloon: String,
    #[serde(default)]
    count: i64,
    #[serde(default)]
    start: f64,
    #[serde(default)]
    duration: f64,
}

/// The round sets of `root`'s game.json, the default rounds first.
fn load_round_sets(root: &Path) -> Vec<(String, Vec<Vec<RoundGroup>>)> {
    #[derive(serde::Deserialize)]
    struct Only {
        #[serde(default)]
        rounds: Vec<Vec<RoundGroup>>,
        #[serde(default)]
        round_sets: std::collections::BTreeMap<String, Vec<Vec<RoundGroup>>>,
    }
    let Ok(text) = std::fs::read_to_string(root.join("game/game.json")) else { return Vec::new() };
    let Ok(o) = serde_json::from_str::<Only>(&text) else { return Vec::new() };
    let mut out = vec![("DefaultRoundSet".to_owned(), o.rounds)];
    out.extend(o.round_sets);
    out
}

/// A tile in the browser.
#[derive(Clone)]
struct Tile { kind: Kind, id: String, name: String, icon: Option<String>, section: String, modded: bool }

/// The bloon browser's sections, in SimpleViewTrees.BuildBloons' order.
const BLOON_SECTIONS: [&str; 4] = ["Bloons", "MOABs", "Bosses", "Special"];

/// The bloon browser's tiles: (section, group key, members with the tile's bloon first).
/// VERIFIED-DECOMP: SimpleViewTrees.BuildGroupNodes @0x1807ced10 makes one tile per group whose
/// bloon is the member named as the key (ignoring case), else the first of SortStandardMembers
/// @0x1807d00e0 (dontShowInSandboxOnRelease, layerNumber, id ignoring case).
/// HYPOTHESIS: groups in a section in that same order of their first member, then by key (GroupBy's
/// OrderBy lambdas were only partly read).
fn bloon_groups(bloons: &[pkg::Entity]) -> Vec<(String, String, Vec<&pkg::Entity>)> {
    let sort = |b: &pkg::Entity| { let (_, _, hide, layer) = b.browse.clone().unwrap_or_default(); (hide, layer, b.id.to_lowercase()) };
    let mut groups: Vec<(String, String, Vec<&pkg::Entity>)> = Vec::new();
    for b in bloons {
        let Some((section, key, ..)) = &b.browse else { continue };
        match groups.iter_mut().find(|g| &g.0 == section && &g.1 == key) {
            Some(g) => g.2.push(b),
            None => groups.push((section.clone(), key.clone(), vec![b])),
        }
    }
    for g in &mut groups {
        g.2.sort_by_key(|b| sort(b));
        if let Some(i) = g.2.iter().position(|b| b.id.eq_ignore_ascii_case(&g.1)) {
            let named = g.2.remove(i);
            g.2.insert(0, named);
        }
    }
    groups.sort_by_cached_key(|g| {
        let first = g.2.iter().map(|b| sort(b)).min().unwrap_or_default();
        (BLOON_SECTIONS.iter().position(|s| *s == g.0).unwrap_or(9), first.0, first.1, g.1.to_lowercase())
    });
    groups
}

/// The Properties tags: true / false fields, and one per bit of a flags field.
fn prop_tags(fields: &[Field]) -> Vec<(&Field, Option<(i64, String)>)> {
    fields.iter().filter(|f| (f.is_bool() || f.is_bits()) && !f.g.starts_with('w') && !f.g.starts_with('a'))
        .flat_map(|f| if f.is_bits() { f.m.iter().map(|(b, k)| (f, Some((*b, k.clone())))).collect::<Vec<_>>() } else { vec![(f, None)] })
        .collect()
}

/// A bloon view's variant chip.
struct Variant { id: String, label: String, icon: Option<String>, selected: bool, elite_toggle: bool }

/// The value editor open on one field.
#[derive(Clone)]
struct ParamEdit { field: Field, target: Target, op: Op, reach: Reach, text: String }

pub struct ModEditor {
    root: PathBuf,
    loc: HashMap<String, String>,
    node: Option<Node>,
    open: bool,
    view: View,
    // templates cut out of the prefabs
    game_view: Option<Node>,
    tower_view: Option<Node>,
    /// ComponentBloonView (a bloon's entity view) and its variant chip (ModEditorSelectableIconButton).
    bloon_view: Option<Node>,
    t_variant: Option<Node>,
    t_section: Option<Node>,
    t_tile: Option<Node>,
    t_filter: Option<Node>,
    t_slider: Option<Node>,
    t_params: Option<Node>,
    t_tags: Option<Node>,
    t_tag: Option<Node>,
    t_tabs: Option<Node>,
    t_tab: Option<Node>,
    t_header: Option<Node>,
    t_upgrade: Option<Node>,
    t_hero: Option<Node>,
    t_item: Option<Node>,
    t_row: Option<Node>,
    /// ParameterModListPanel's LinkedModTemplate row.
    t_link: Option<Node>,
    /// The Linked changes panel is open over the value editor.
    links: bool,
    /// ModEditorChildrenContainer and its ModEditorChildCard (the bloon view's children).
    t_children: Option<Node>,
    t_child: Option<Node>,
    /// ModEditorVisualStatesContainer and its ModEditorVisualStatesCard (the bloon view's states).
    t_states: Option<Node>,
    t_state: Option<Node>,
    /// ModEditorSecondaryItem (one row of the sub-tower tab's list).
    t_secondary: Option<Node>,
    /// ComponentRoundSetView, when the game's prefab is there.
    round_view: Option<Node>,
    /// The game's round sets (game.json `rounds` as "DefaultRoundSet", then `round_sets`), read
    /// in the background the first time the Rounds rail is opened.
    round_sets: Option<Vec<(String, Vec<Vec<RoundGroup>>)>>,
    round_job: Option<std::thread::JoinHandle<Vec<(String, Vec<Vec<RoundGroup>>)>>>,
    /// The round set open in the round view, and its selected round.
    round_sel: Option<(usize, usize)>,
    // data
    catalog: Option<Catalog>,
    catalog_job: Option<std::sync::Arc<std::sync::atomic::AtomicU8>>,
    families: HashMap<String, Family>,
    upgrade_icons: HashMap<String, String>,
    icons_registered: bool,
    draft: Draft,
    saved: Option<PathBuf>,
    dirty: bool,
    // browser
    rail: Rail,
    filter: usize,
    search: String,
    tiles: Vec<Tile>,
    // entity view
    sel: Option<Sel>,
    /// The views a nested sub-tower was opened from (TowerViewModel.AddSubTowerItem's JumpTo ->
    /// ObjectViewModel.NestedIn), each with its tab; the entity view's back button pops one.
    nest: Vec<(Sel, usize)>,
    tab: usize,
    show_icon: bool,
    portrait: Option<String>,
    param: Option<ParamEdit>,
    reach: Reach,
    side: bool,
    focus: Option<Focus>,
    /// The frame's rename: SetNamePopup (EntityViewModel.HandleEditNameClicked) and its text, and
    /// when it opened.
    name_popup: Option<Node>,
    rename: Option<(String, f64)>,
    scroll: [f32; 4],
    status: String,
    summary: Option<pkg::Summary>,
    imports_at_save: Option<u64>,
    confirm_delete: bool,
    /// Leaving with unsaved changes was asked once (a second time leaves).
    confirm_leave: bool,
    /// Tiles per row in the browser's grids (from the last frame's width).
    grid_cols: usize,
    rebuild: bool,
    /// RRBTD6_MOD_EDITOR's screen, until the catalog is in (autotest screenshots).
    autotest: Option<String>,
}

fn place(n: &mut Node, anchor: Vec2, pivot: Vec2, pos: Vec2, size: Vec2) {
    n.rt.amin = anchor;
    n.rt.amax = anchor;
    n.rt.pivot = pivot;
    n.rt.pos = pos;
    n.rt.size = size;
}
fn take_child(n: &mut Node, path: &str, name: &str) -> Option<Node> {
    let p = n.find_mut(path)?;
    let at = p.children.iter().position(|c| c.name == name)?;
    Some(p.children.remove(at))
}
fn text_of(n: &mut Node, path: &str, s: &str) {
    n.set_text(path, s);
}
/// A plain text node (the status line).
fn text_node(name: &str, size: f32) -> Node {
    Node::from_json(&serde_json::json!({"name": name, "active": true, "comps": [{"type": "TextMeshProUGUI", "enabled": true, "text": "",
        "m_fontSize": size, "m_fontSizeBase": size, "m_HorizontalAlignment": 2, "m_VerticalAlignment": 512, "color": [1, 1, 1, 1]}]}))
}

impl ModEditor {
    pub fn load(root: &Path, loc: HashMap<String, String>) -> Self {
        let prefab = |name: &str| Node::load(&root.join(format!("ui/prefabs/{name}.json")));
        let mut node = None;
        let (mut game_view, mut tower_view) = (prefab("ComponentGameView"), prefab("ComponentTowerView"));
        let (mut t_section, mut t_tile, mut t_filter, mut t_slider, mut t_params, mut t_tags, mut t_tag, mut t_tabs, mut t_tab) =
            (None, None, None, None, None, None, None, None, None);
        let (mut t_upgrade, mut t_hero, mut t_item, mut t_row) = (None, None, None, None);
        let mut t_link = None;
        let round_view = prefab("ComponentRoundSetView");
        let (t_children, t_child) = (prefab("ModEditorChildrenContainer"), prefab("ModEditorChildCard"));
        let (t_states, t_state) = (prefab("ModEditorVisualStatesContainer"), prefab("ModEditorVisualStatesCard"));
        let t_secondary = prefab("ModEditorSecondaryItem");
        let t_header = prefab("ModEditorSectionHeader");
        let mut bloon_view = prefab("ComponentBloonView");
        let mut t_variant = None;
        if let Some(b) = bloon_view.as_mut() {
            let edits = "ModEditor/Container/ScrollRect/Mask/EditsContainer";
            if let Some(crate::uitree::Layout::Line { pad, .. }) = b.find_mut(edits).and_then(|n| n.layout.as_mut()) {
                pad[2] += 90.0;
            }
            if let Some(e) = b.find_mut(edits) {
                e.children.clear();
            }
            t_variant = take_child(b, "ModEditor/Container/ModDisplay/ModDisplay/Toggles", "ModEditorSelectableIconButton");
        }
        if let (Some(mut mp), Some(mut fr)) = (prefab("ModPackageView"), prefab("GameEditorEntityView")) {
            // The mod's page: a draft's (no sharing, versions, accolades or online parts).
            for p in ["Background/TopInfo/ReportButton", "Content/AccoladeDisplayButtons", "Content/VersionHistoryBtn", "Content/SubmissionStates",
                      "Content/CreateModeStuff", "Content/PlayModeStuff", "Content/SecondaryActionsLeft/DuplicateBtn", "Content/SecondaryActionsRight",
                      "Content/ModImage/Permissions", "Content/ModImage/DownloadsGroup", "Content/ModImage/Thumbnail/EditThumbnail",
                      "Content/ButtonGroup/RemoveBtn", "Background/TopInfo/PanelBg/ContentPreviewSection"] {
                mp.set_active(&format!("Panel/{p}"), false);
            }
            mp.set_active("Panel/Content/ButtonGroup/EditBtn", true);
            mp.set_active("ModReportConfirmPopup", false);
            // (A page over the Mods page: its dark backdrop.)
            mp.set_active("BrowserBackdrop", true);
            t_item = mp.find_mut("Panel/Content/ModContent/ModContentPreview/ContentLayout").and_then(|c| std::mem::take(&mut c.children).into_iter().next());
            // The frame: Home, Mod List, the title, Reset, Save (no Play / Sandbox here).
            for p in ["PlayButton", "SandboxButton", "LoadingButton", "ExtraButtons", "TitleBanner/InfoBtn", "ModListBtn/WarningPip"] {
                fr.set_active(&format!("BG/TopInfo/{p}"), false);
            }
            if let Some(c) = fr.find_mut("BG/ComponentView") {
                c.children.clear();
            }
            fr.set_active("BG/SidePanelRoot/ModEditorSidePanel", false);
            fr.set_active("BG/ParameterEditRoot/ParameterEditorPanel", false);
            fr.set_active("BG/OverlayRoot/ParameterModListPanel", false);
            t_link = take_child(&mut fr, "BG/OverlayRoot/ParameterModListPanel/Panel/ScrollRect/Viewport/ListContent", "LinkedModTemplate");
            fr.set_active("BG/PopupViewRoot", false);
            fr.set_active("BG/OverlayDismissBackdrop", false);
            t_row = fr.find_mut("BG/SidePanelRoot/ModEditorSidePanel/ScrollRect/Viewport/ModListContent").and_then(|c| std::mem::take(&mut c.children).into_iter().next());
            // The page's way back (the game's is the foreground's back button, under this screen):
            // the editor's back arrow, cleanly in the top-left corner of ModPackageView.
            if let Some(mut back) = fr.find("BG/ScrollBreadcrumbs/BackButton").cloned() {
                back.name = "CloseBtn".into();
                back.active = true;
                place(&mut back, vec2(0.0, 1.0), vec2(0.0, 1.0), vec2(44.0, -36.0), vec2(150.0, 150.0));
                mp.children.push(back);
            }
            if let Some(b) = fr.find_mut("BG/ScrollBreadcrumbs/Mask/Content") {
                b.children.truncate(1);
            }
            let mut status = text_node(STATUS, 38.0);
            place(&mut status, vec2(0.5, 0.0), vec2(0.5, 0.0), vec2(0.0, 8.0), vec2(3600.0, 50.0));
            let mut root_node = Node::from_json(&serde_json::json!({"name": "ModEditorRoot", "active": true}));
            mp.name = "ModPackageView".into();
            fr.name = "GameEditorEntityView".into();
            root_node.children = vec![mp, fr, status];
            node = Some(root_node);
        }
        if let Some(g) = game_view.as_mut() {
            for p in ["RailQuestBtn", "RailAdvancedBtn"] {
                g.set_active(&format!("Panel/Layout/RailScroll/Mask/Layout/{p}"), false);
            }
            g.set_active("Panel/LoadingWheel", false);
            t_filter = take_child(g, "Panel/Layout/Content/ScrollRect/ContentFilters", "ModSelectionFilterTemplate");
            if let Some(f) = g.find_mut("Panel/Layout/Content/ScrollRect/ContentFilters") {
                f.children.clear();
            }
            t_section = take_child(g, "Panel/Layout/Content/ScrollRect/Viewport/ContentLayout", "ComponentSectionTemplate");
            if let Some(s) = t_section.as_mut() {
                t_tile = take_child(s, "ComponentGrid", "ComponentBtnTemplate");
                if let Some(grid) = s.find_mut("ComponentGrid") {
                    grid.children.clear();
                }
            }
        }
        if let Some(t) = tower_view.as_mut() {
            let left = "ModEditor/Container/ModDisplay/Mask/GameAssetContent";
            let edits = "ModEditor/Container/ScrollRect/Mask/EditsContainer";
            t.set_active(&format!("{left}/GameAssetDisplay/RenameButton"), false);
            // (Both columns start under the breadcrumb bar shown over their tops.)
            for p in [left, edits] {
                if let Some(crate::uitree::Layout::Line { pad, .. }) = t.find_mut(p).and_then(|n| n.layout.as_mut()) {
                    pad[2] += 90.0;
                }
            }
            t.set_active(&format!("{left}/SideItems"), false);
            t_upgrade = t.find_mut(&format!("{left}/PathSelection/TopPath")).and_then(|p| {
                let at = p.children.iter().position(|c| c.name == "ModEditorUpgrade")?;
                Some(p.children.remove(at))
            });
            for path in ["TopPath", "MiddlePath", "BottomPath"] {
                if let Some(p) = t.find_mut(&format!("{left}/PathSelection/{path}")) {
                    p.children.retain(|c| c.name != "ModEditorUpgrade");
                }
            }
            t_hero = take_child(t, &format!("{left}/HeroLevels"), "ModEditorHeroUpgrade");
            if let Some(e) = t.find_mut(edits) {
                let mut kids = std::mem::take(&mut e.children).into_iter();
                t_params = kids.next();
                t_tags = kids.next();
                t_tabs = kids.next();
            }
            if let Some(p) = t_params.as_mut() {
                t_slider = p.children.drain(..).next();
            }
            if let Some(tg) = t_tags.as_mut() {
                t_tag = tg.children.iter().position(|c| c.name == "ModEditorTag").map(|i| tg.children.remove(i));
            }
            if let Some(tb) = t_tabs.as_mut() {
                if let Some(tabs) = tb.find_mut("Tabs") {
                    t_tab = tabs.children.drain(..).next();
                }
                if let Some(main) = tb.find_mut("MainSectionContent") {
                    main.children.retain(|c| c.name == "ModEditorSectionHeader");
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
        Self {
            root: root.to_path_buf(), loc, node, open: false, view: View::Manifest, game_view, tower_view, bloon_view, t_variant, t_section, t_tile, t_filter, t_slider,
            t_params, t_tags, t_tag, t_tabs, t_tab, t_header, t_upgrade, t_hero, t_item, t_row, t_link, links: false, t_children, t_child, t_states, t_state, t_secondary, round_view, round_sets: None, round_job: None, round_sel: None, catalog: None, catalog_job: None,
            families: HashMap::new(), upgrade_icons, icons_registered: false, draft: Draft::default(), saved: None, dirty: false,
            rail: Rail::Monkeys, filter: 0, search: String::new(), tiles: Vec::new(), sel: None, nest: Vec::new(), tab: 0, show_icon: false, portrait: None, param: None, reach: Reach::CascadeAll,
            side: false, focus: None, name_popup: None, rename: None, scroll: [0.0; 4], status: String::new(), summary: None, imports_at_save: None, confirm_delete: false, confirm_leave: false, grid_cols: 7, rebuild: true, autotest: None,
        }
    }

    pub fn available(&self) -> bool {
        self.node.is_some() && self.game_view.is_some() && self.tower_view.is_some()
    }
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens on a new mod (None) or one made in the editor (its file).
    pub fn open(&mut self, path: Option<&Path>) {
        self.draft = path.and_then(Draft::load).unwrap_or_else(|| Draft::new(&self.text("NewMod", "New Mod")));
        self.saved = path.map(Path::to_path_buf);
        self.dirty = false;
        self.open = true;
        self.view = View::Manifest;
        self.sel = None;
        self.nest.clear();
        self.param = None;
        self.side = false;
        self.focus = None;
        self.search.clear();
        self.scroll = [0.0; 4];
        self.show_icon = false;
        self.portrait = None;
        self.confirm_delete = false;
        self.confirm_leave = false;
        self.rename = None;
        self.status.clear();
        self.summary = self.saved.as_ref().and_then(|p| pkg::summary(&crate::modding::directory(&self.root), p));
        self.imports_at_save = None;
        self.rebuild = true;
        self.catalog_job = Some(crate::official_mods::catalog_in_background(&self.root));
        // Autotest: RRBTD6_MOD_EDITOR=browse|tower|param|summary opens there (screenshots).
        if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
            if let Ok(v) = std::env::var("RRBTD6_MOD_EDITOR") {
                self.autotest = Some(v);
            }
        }
    }

    fn text(&self, key: &str, fallback: &str) -> String {
        self.loc.get(key).cloned().unwrap_or_else(|| fallback.to_owned())
    }
    /// A label key's text: the localization, else the key spaced out.
    fn label(&self, key: &str) -> String {
        self.loc.get(key).cloned().unwrap_or_else(|| if key.contains(' ') { key.to_owned() } else { crate::spaced(key) })
    }
    fn name_of(&self, id: &str) -> String {
        self.loc.get(id).cloned().unwrap_or_else(|| crate::spaced(id))
    }
    fn seed_label(&self, seed: &str) -> String {
        SEED_LABELS.iter().find(|(s, _)| *s == seed).map_or_else(|| crate::spaced(seed), |(_, k)| self.label(k))
    }
    fn family(&mut self, base: &str) -> Option<Family> {
        if !self.families.contains_key(base) {
            let f = Family::load(&pkg::catalog_dir(&self.root), base)?;
            self.families.insert(base.to_owned(), f);
        }
        self.families.get(base).cloned()
    }
    /// A tower tier's name as the editor shows it: "Dart Monkey 2-0-0", a hero's level.
    fn tier_title(&self, family: &Family, t: &Tier) -> String {
        let name = self.name_of(&family.id);
        let [a, b, c] = t.tiers3();
        if t.paragon {
            return format!("{name} {}", self.text("Paragon", "Paragon"));
        }
        if self.is_hero(family) {
            return format!("{name} {} {a}", self.text("Level", "Level"));
        }
        format!("{name} {a}-{b}-{c}")
    }
    fn is_hero(&self, family: &Family) -> bool {
        self.catalog.as_ref().and_then(|c| c.towers.iter().find(|t| t.id == family.id)).and_then(|t| t.set) == Some(16)
    }

    // ---- the browser's tiles ----------------------------------------------------------------------
    fn filters(&self) -> Vec<String> {
        let mut out = vec!["All".to_owned()];
        match self.rail {
            Rail::Monkeys => out.extend(TOWER_SETS.iter().map(|(n, _)| n.to_string())),
            Rail::Bloons => out.extend(BLOON_SECTIONS.map(String::from)),
            Rail::Knowledge => out.extend(KNOWLEDGE_SETS.map(String::from)),
            Rail::Powers | Rail::Rounds => {}
        }
        out
    }
    fn make_tiles(&self) -> Vec<Tile> {
        let Some(c) = &self.catalog else { return Vec::new() };
        let edited = self.draft.edited();
        let modded = |kind: Kind, base: &str| edited.iter().any(|(k, b, _)| *k == kind && b == base);
        let filter = self.filters().get(self.filter).cloned().unwrap_or_default();
        let q = self.search.to_lowercase();
        let mut out: Vec<Tile> = match self.rail {
            Rail::Monkeys => c.towers.iter().filter_map(|t| {
                let (section, _) = TOWER_SETS.iter().find(|(_, s)| Some(*s) == t.set)?;
                Some(Tile { kind: Kind::Tower, id: t.id.clone(), name: self.name_of(&t.id), icon: t.icon.clone().or_else(|| Some(format!("{}Icon", t.id))), section: section.to_string(), modded: modded(Kind::Tower, &t.id) })
            }).collect(),
            Rail::Bloons => bloon_groups(&c.bloons).into_iter().map(|(section, key, members)| {
                let rep = members[0];
                // A group of one is a leaf named by its bloon; more: a branch named by its key
                // (SimpleViewTrees.BuildGroupNodes @0x1807ced10).
                let name = if members.len() == 1 { self.name_of(&rep.id) } else { self.name_of(&key) };
                let is_modded = members.iter().any(|b| modded(Kind::Bloon, b.base_id.as_deref().unwrap_or(&b.id)) || modded(Kind::Bloon, &b.id));
                Tile { kind: Kind::Bloon, id: rep.id.clone(), name, icon: rep.icon.clone(), section, modded: is_modded }
            }).collect(),
            Rail::Knowledge => c.knowledge.iter().map(|k| {
                let section = KNOWLEDGE_SETS.get(k.category.unwrap_or(0) as usize).copied().unwrap_or("Primary");
                Tile { kind: Kind::Knowledge, id: k.id.clone(), name: self.name_of(&k.id), icon: k.icon.clone(), section: section.into(), modded: modded(Kind::Knowledge, &k.id) }
            }).collect(),
            Rail::Powers => c.powers.iter().map(|p| Tile { kind: Kind::Power, id: p.id.clone(), name: self.name_of(&p.id), icon: p.icon.clone(), section: "Powers".into(), modded: modded(Kind::Power, &p.id) }).collect(),
            // (One tile per round set, read-only: the default rounds, then the shipped sets.)
            Rail::Rounds => self.round_sets.iter().flatten().map(|(id, _)| Tile { kind: Kind::Knowledge, id: id.clone(), name: crate::spaced(id), icon: None, section: "Rounds".into(), modded: false }).collect(),
        };
        out.retain(|t| (filter == "All" || t.section == filter) && (q.is_empty() || t.name.to_lowercase().contains(&q) || t.id.to_lowercase().contains(&q)));
        out
    }

    // ---- building the tree ------------------------------------------------------------------------
    fn bind(&mut self) {
        let Some(mut n) = self.node.take() else { return };
        n.set_active("ModPackageView", self.view == View::Manifest);
        n.set_active("GameEditorEntityView", self.view != View::Manifest);
        text_of(&mut n, STATUS, &self.status.clone());
        if self.view == View::Manifest {
            self.bind_manifest(&mut n);
        } else {
            self.bind_frame(&mut n);
            n.set_active("GameEditorEntityView/BG/OverlayDismissBackdrop", self.side || self.param.is_some());
            if self.rebuild {
                if let Some(c) = n.find_mut(COMP) {
                    c.children.clear();
                    let view = match self.view {
                        View::Browse => self.game_view.clone(),
                        _ if self.round_sel.is_some() => self.round_view.clone().map(|mut v| { v.name = "Entity".into(); v }),
                        _ if self.bloon_selected() => self.bloon_view.clone().map(|mut v| { v.name = "Entity".into(); v }),
                        _ => self.tower_view.clone().map(|mut v| { v.name = "Entity".into(); v }),
                    };
                    c.children.extend(view);
                }
                match self.view {
                    View::Browse => self.bind_browser(&mut n),
                    View::Entity if self.round_sel.is_some() => self.bind_round(&mut n),
                    View::Entity => self.bind_entity(&mut n),
                    View::Manifest => {}
                }
            }
            self.bind_param(&mut n);
            self.bind_links(&mut n);
            self.bind_side(&mut n);
        }
        self.rebuild = false;
        self.node = Some(n);
    }

    fn bind_manifest(&mut self, n: &mut Node) {
        let caret = |on: bool| if on && (get_time() * 2.0) as i64 % 2 == 0 { "|" } else { "" };
        let name = format!("{}{}", self.draft.name, caret(self.focus == Some(Focus::Name)));
        text_of(n, &format!("{MP}/Background/TopInfo/ModNameInput/Text Area/Text"), &name);
        let desc = if self.draft.description.is_empty() && self.focus != Some(Focus::Description) {
            "Click to describe what your mod does.".to_owned()
        } else {
            format!("{}{}", self.draft.description, caret(self.focus == Some(Focus::Description)))
        };
        text_of(n, &format!("{MP}/Content/DescriptionColumn/ModDescription/DescriptionInput/Text Area/Text"), &desc);
        text_of(n, &format!("{MP}/Content/DescriptionColumn/DescriptionTitle"), &self.text("Description", "Description"));
        text_of(n, &format!("{MP}/Content/ModContent/ContentTitle"), &self.text("Changes", "Changes"));
        n.set_active(&format!("{MP}/Content/DescriptionColumn/ModDescription/EditDescriptionIcon"), self.focus != Some(Focus::Description));
        n.set_active(&format!("{MP}/Content/DescriptionColumn/ModDescription/DoneDescriptionIcon"), self.focus == Some(Focus::Description));
        text_of(n, &format!("{MP}/Content/ButtonGroup/EditBtn/Text"), &self.text("EditMod", "Edit Mod"));
        text_of(n, &format!("{MP}/Content/ButtonGroup/PreviewContentBtn/Text"), &self.text("Save", "Save"));
        n.set_sprite(&format!("{MP}/Content/ButtonGroup/PreviewContentBtn/Image"), Some("GreenBtnLong"));
        n.set_sprite(&format!("{MP}/Content/ButtonGroup/EditBtn/Image"), Some("BlueBtnLong"));
        n.set_sprite(&format!("{MP}/Content/ModImage/Thumbnail/Icon"), Some(MOD_ICON));
        if let Some(img) = n.find_mut(&format!("{MP}/Content/ModImage/Thumbnail/Icon")).and_then(|n| n.img.as_mut()) {
            img.preserve = true;
        }
        if self.rebuild {
            let edited = self.draft.edited();
            let items: Vec<Node> = edited.iter().enumerate().filter_map(|(i, (kind, base, name))| {
                let mut it = self.t_item.clone()?;
                it.name = format!("I{i}");
                it.active = true;
                let (title, icon) = self.entity_face(*kind, base, name);
                it.set_text("ItemLbl", &title);
                it.set_sprite("Icon", Some(icon.as_deref().unwrap_or(MOD_ICON)));
                Some(it)
            }).collect();
            if let Some(c) = n.find_mut(&format!("{MP}/Content/ModContent/ModContentPreview/ContentLayout")) {
                c.children = items;
            }
        }
        text_of(n, &format!("{MP}/Content/SecondaryActionsLeft/DeleteBtn/Txt"), "Delete");
    }

    /// An edited entity's title and icon.
    /// The entity view shows a bloon (ComponentBloonView).
    fn bloon_selected(&self) -> bool {
        self.bloon_view.is_some() && matches!(&self.sel, Some(Sel::Simple { kind: Kind::Bloon, .. }))
    }

    /// BloonViewModel.RebuildVariantOptions (VERIFIED-DECOMP @0x1806d8a50 / RebuildBossVariantOptions
    /// @0x1806d7ff0): a boss offers its Elite switch then tiers 1..5 of the same kind (BossVariants.Id
    /// = base + "Elite"? + tier; label the tier number); any other bloon BaseType + its trait
    /// combinations (TRAIT_VARIANTS), labelled by TraitLabel (the localized "Regrow", "Fortified",
    /// "Camo" it has, HYPOTHESIS: joined by a space; none: "Standard", the prefab's TypeLabel text). Selected = this bloon.
    fn bloon_variants(&self, entity: &Entity) -> Vec<Variant> {
        let Some(c) = self.catalog.as_ref() else { return Vec::new() };
        let base = entity.base_id.clone().unwrap_or_else(|| entity.id.clone());
        let find = |id: &str| c.bloons.iter().find(|b| b.id == id);
        if entity.groups.iter().any(|g| g == "Boss") {
            let rest = entity.id.strip_prefix(base.as_str()).unwrap_or("");
            let elite = rest.starts_with("Elite");
            let tier: u32 = rest.trim_start_matches("Elite").parse().unwrap_or(1);
            let mut out = Vec::new();
            let other = format!("{base}{}{tier}", if elite { "" } else { "Elite" });
            if let Some(b) = find(&other) {
                out.push(Variant { id: b.id.clone(), label: self.text("Elite", "Elite"), icon: b.icon.clone(), selected: elite, elite_toggle: true });
            }
            for t in 1..=5u32 {
                let id = format!("{base}{}{t}", if elite { "Elite" } else { "" });
                if let Some(b) = find(&id) {
                    out.push(Variant { id: b.id.clone(), label: t.to_string(), icon: b.icon.clone(), selected: t == tier, elite_toggle: false });
                }
            }
            return out;
        }
        TRAIT_VARIANTS.iter().filter_map(|&(regrow, fortified, camo)| {
            let id = format!("{base}{}{}{}", if regrow { "Regrow" } else { "" }, if fortified { "Fortified" } else { "" }, if camo { "Camo" } else { "" });
            let b = find(&id)?;
            let parts: Vec<String> = [(regrow, "Regrow"), (fortified, "Fortified"), (camo, "Camo")].iter()
                .filter(|(on, _)| *on).map(|(_, k)| self.text(k, k)).collect();
            let label = if parts.is_empty() { self.text("Standard", "Standard") } else { parts.join(" ") };
            Some(Variant { id: b.id.clone(), label, icon: b.icon.clone(), selected: b.id == entity.id, elite_toggle: false })
        }).collect()
    }

    fn entity_face(&self, kind: Kind, base: &str, name: &str) -> (String, Option<String>) {
        let c = self.catalog.as_ref();
        match kind {
            Kind::Tower => {
                let icon = c.and_then(|c| c.towers.iter().find(|t| t.id == base)).and_then(|t| t.icon.clone()).or_else(|| Some(format!("{base}Icon")));
                let tiers = pkg::tiers_of_name(name);
                let title = if name == base { self.name_of(base) } else if name.contains('-') { format!("{} {}-{}-{}", self.name_of(base), tiers[0], tiers[1], tiers[2]) } else { self.name_of(name) };
                (title, icon)
            }
            Kind::Bloon => (self.name_of(name), c.and_then(|c| c.bloons.iter().find(|b| b.id == name || b.base_id.as_deref() == Some(name))).and_then(|b| b.icon.clone())),
            Kind::Power => (self.name_of(name), c.and_then(|c| c.powers.iter().find(|b| b.id == name)).and_then(|b| b.icon.clone())),
            Kind::Knowledge => (self.name_of(name), None),
            Kind::Upgrade => (self.name_of(name), None),
        }
    }

    fn bind_frame(&mut self, n: &mut Node) {
        text_of(n, &format!("{TOP}/TitleBanner/Title"), &self.draft.name);
        text_of(n, &format!("{TOP}/ModListBtn/ModListLabel"), &self.text("ModList", "Mod List"));
        n.set_active(CRUMBS, self.view == View::Entity);
        if self.view == View::Entity {
            let round_title = self.round_sel.and_then(|(s, _)| self.round_sets.as_ref()?.get(s)).map(|(id, _)| crate::spaced(id));
            let title = match &self.sel {
                _ if round_title.is_some() => round_title.unwrap_or_default(),
                Some(Sel::Tower { family, tier }) => match family.tiers.get(*tier).and_then(|t| t.nested.as_ref()) {
                    Some((name, _)) => crate::spaced(name),
                    None => self.name_of(&family.id),
                },
                Some(Sel::Simple { entity, .. }) => self.name_of(&entity.id),
                None => String::new(),
            };
            if let Some(b) = n.find_mut(&format!("{CRUMBS}/Mask/Content")) {
                if let Some(c) = b.children.first_mut() {
                    c.active = true;
                    c.set_text("Button/Text", &title);
                }
            }
        }
    }

    fn bind_browser(&mut self, n: &mut Node) {
        // The rail: each kind with how many of its entities this mod changes.
        let edited = self.draft.edited();
        for (node, title, rail) in RAILS {
            let p = format!("{RAIL}/{node}");
            let kind = match rail { Rail::Monkeys => Some(Kind::Tower), Rail::Bloons => Some(Kind::Bloon), Rail::Knowledge => Some(Kind::Knowledge), Rail::Powers => Some(Kind::Power), Rail::Rounds => None };
            let count = edited.iter().filter(|(k, ..)| Some(*k) == kind).count();
            text_of(n, &format!("{p}/Content/TextCol/Title"), title);
            text_of(n, &format!("{p}/Content/TextCol/Row/Modded/ModdedAmountTxt"), &count.to_string());
            n.set_active(&format!("{p}/Content/TextCol/Row/Modded"), count > 0);
            text_of(n, &format!("{p}/Content/TextCol/Row/LastEdited"), "");
            n.set_active(&format!("{p}/BgSelected"), rail == self.rail);
        }
        let (_, title, _) = RAILS.iter().find(|r| r.2 == self.rail).copied().unwrap_or(RAILS[0]);
        text_of(n, &format!("{GSCROLL}/Header/HeaderTypeTxt"), title);
        let modded = self.tiles.iter().filter(|t| t.modded).count();
        text_of(n, &format!("{GSCROLL}/Header/Modded/ModdedAmountTxt"), &modded.to_string());
        n.set_active(&format!("{GSCROLL}/Header/Modded"), modded > 0);
        let search = if self.search.is_empty() && self.focus != Some(Focus::Search) { String::new() } else { format!("{}{}", self.search, if self.focus == Some(Focus::Search) { "|" } else { "" }) };
        text_of(n, &format!("{GSCROLL}/Header/SearchPanel/SearchBar/Text Area/SearchText"), &search);
        text_of(n, &format!("{GSCROLL}/Header/SearchPanel/SearchBar/Text Area/SearchPlaceholder"), if search.is_empty() { "Search..." } else { "" });
        let filters: Vec<Node> = self.filters().iter().enumerate().filter_map(|(i, f)| {
            let mut t = self.t_filter.clone()?;
            t.name = format!("F{i}");
            t.set_text("FilterLabel", f);
            t.set_active("FillSelected", i == self.filter);
            Some(t)
        }).collect();
        if let Some(c) = n.find_mut(&format!("{GSCROLL}/ContentFilters")) {
            c.children = filters;
        }
        // Sections in the filters' order, each a grid of tiles.
        let mut order: Vec<String> = Vec::new();
        for t in &self.tiles {
            if !order.contains(&t.section) {
                order.push(t.section.clone());
            }
        }
        let filters = self.filters();
        order.sort_by_key(|s| filters.iter().position(|f| f == s).unwrap_or(99));
        let mut sections = Vec::new();
        for (si, s) in order.iter().enumerate() {
            let Some(mut sec) = self.t_section.clone() else { break };
            sec.name = format!("S{si}");
            sec.set_text("HeaderRow/Label", s);
            let count = self.tiles.iter().filter(|t| &t.section == s).count();
            sec.set_text("HeaderRow/Count", &count.to_string());
            let tiles: Vec<Node> = self.tiles.iter().enumerate().filter(|(_, t)| &t.section == s).filter_map(|(i, t)| {
                let mut b = self.t_tile.clone()?;
                b.name = format!("T{i}");
                b.active = true;
                b.set_text("Container/Content/Name", &t.name);
                b.set_sprite("Container/Content/IconSlot/Icon", Some(t.icon.as_deref().unwrap_or(MOD_ICON)));
                b.set_active("Modded", t.modded);
                b.set_active("Delete", false);
                Some(b)
            }).collect();
            if let Some(g) = sec.find_mut("ComponentGrid") {
                // (A flexible GridLayoutGroup's height: rows at the width it has.)
                let rows = tiles.len().div_ceil(self.grid_cols.max(1)) as f32;
                let h = rows * 452.44 + (rows - 1.0).max(0.0) * 24.0;
                g.le_min.y = h;
                g.le_pref.y = h;
                g.children = tiles;
            }
            sections.push(sec);
        }
        if sections.is_empty() {
            let mut msg = text_node("Empty", 70.0);
            msg.le_pref = vec2(2000.0, 300.0);
            if let Some(t) = &mut msg.txt {
                t.text = if self.catalog.is_none() { "Reading the game's data...".into() } else { "Nothing matches.".into() };
            }
            sections.push(msg);
        }
        if let Some(c) = n.find_mut(GLIST) {
            c.children = sections;
        }
    }

    /// The fields an entity view shows: (target, fields).
    fn entity_fields(&self) -> Option<(Target, Vec<Field>)> {
        match self.sel.as_ref()? {
            Sel::Tower { family, tier } => {
                let t = family.tiers.get(*tier)?;
                let mut fields = t.fields.clone();
                // Its own upgrade's cost (BuildUpgradeCostSlider): an Upgrade entity's fields.
                if let Some(u) = t.upgrade.as_ref().and_then(|u| family.upgrades.iter().find(|x| &x.name == u)) {
                    fields.extend(u.fields.iter().cloned().map(|mut f| { f.g = "Upgrade".into(); f }));
                }
                Some((Target { kind: Kind::Tower, name: t.name.clone(), base: family.id.clone(), guid: t.guid.clone(), tiers: t.tiers3() }, fields))
            }
            Sel::Simple { kind, entity } => Some((Target { kind: *kind, name: entity.id.clone(), base: entity.base_id.clone().unwrap_or_else(|| entity.id.clone()),
                guid: entity.guid.clone().unwrap_or_default(), tiers: [0; 3] }, entity.fields.clone())),
        }
    }
    /// The target a field's change is made on (an upgrade's cost: the Upgrade entity).
    fn target_for(&self, target: &Target, f: &Field) -> Target {
        if f.g == "Upgrade" {
            if let Some(Sel::Tower { family, tier }) = &self.sel {
                if let Some(u) = family.tiers.get(*tier).and_then(|t| t.upgrade.as_ref()).and_then(|u| family.upgrades.iter().find(|x| &x.name == u)) {
                    return Target { kind: Kind::Upgrade, name: u.name.clone(), base: u.name.clone(), guid: u.guid.clone().unwrap_or_default(), tiers: [0; 3] };
                }
            }
        }
        target.clone()
    }
    fn field_change(&self, target: &Target, f: &Field) -> Option<&Change> {
        let t = self.target_for(target, f);
        self.draft.change_for(&t.name, &f.k)
    }
    fn value_text(f: &Field, v: f64) -> String {
        if f.t == "i" || v.fract() == 0.0 { format!("{}", v.round() as i64) } else { format!("{}", (v * 10000.0).round() / 10000.0) }
    }
    fn reach_name(&self, r: Reach) -> String {
        self.label(r.label_key())
    }

    fn slider(&self, f: &Field, change: Option<&Change>, i: usize) -> Option<Node> {
        let mut s = self.t_slider.clone()?;
        s.name = format!("P{i}");
        s.set_text("Container/ParameterInfo/ParameterLabel", &self.label(&f.l));
        let shown = match change {
            Some(c) => match &c.value { Amount::Num(v) => Self::value_text(f, c.op.apply(f.number(), *v)), Amount::Bool(b) => b.to_string() },
            None => Self::value_text(f, f.number()),
        };
        s.set_text("Container/ParameterAmount/ParameterAmountTxt", &shown);
        let off = f.x.is_some();
        s.set_active("Container/ContainerStates/OriginalValueState", !off && change.is_none());
        s.set_active("Container/ContainerStates/BehaviourOffState", off);
        s.set_active("Container/ContainerStates/ModUpdatedState", change.is_some());
        s.set_active("Container/ContainerStates/ModLinkedState", false);
        if let Some(c) = change {
            let tag = format!("{} {}", c.op.label(), self.reach_name(c.reach));
            s.set_text("Container/ContainerStates/ModUpdatedState/UpdatedTag/TagLabel", &tag);
            s.set_sprite("Container/ContainerStates/ModUpdatedState/UpdatedTag/LinkTypeIcon", Some(c.reach.icon()));
        }
        s.set_active("Container/EditParameterBtn", !off);
        if off {
            s.alpha = 0.55;
        }
        Some(s)
    }

    fn tag(&self, name: String, label: &str, on: bool, changed: Option<Reach>, off: bool) -> Option<Node> {
        let mut t = self.t_tag.clone()?;
        t.name = name;
        t.active = true;
        t.set_text("Container/TagLabel", label);
        t.set_active("Container/TagIcon", false);
        t.set_active("Container/ContainerStates/AvailableState", !on && !off);
        t.set_active("Container/ContainerStates/TagSelected", on && !off);
        t.set_active("Container/ContainerStates/BehaviourOffState", off);
        t.set_active("LockedState", off);
        t.set_active("ModLinkedState", false);
        t.set_active("ModUpdatedState", changed.is_some());
        if let Some(r) = changed {
            t.set_sprite("ModUpdatedState/UpdatedTag/LinkTypeIcon", Some(r.icon()));
        }
        if off {
            t.alpha = 0.55;
        }
        Some(t)
    }

    fn header(&self, name: &str, title: &str, reset: bool) -> Option<Node> {
        let mut h = self.t_header.clone()?;
        h.name = name.into();
        h.set_text("SectionTitle", title);
        for p in ["RenameBtn", "RemoveButton", "ExpandBtn", "Actions", "Icon"] {
            h.set_active(p, false);
        }
        h.set_active("ResetBtn", reset);
        Some(h)
    }

    fn bind_entity(&mut self, n: &mut Node) {
        let Some((target, fields)) = self.entity_fields() else { return };
        // The left panel: portrait, name, tier; a tower's tiers (base, paragon, paths / levels).
        let (mut title, mut icon) = self.entity_face(target.kind, &target.base, &target.base);
        // A sub-tower opened nested shows itself (no portrait, tier badge or upgrade paths).
        let nested = match &self.nest.is_empty() { false => match &self.sel { Some(Sel::Tower { family, tier }) => family.tiers.get(*tier).and_then(|t| t.nested.clone()), _ => None }, true => None };
        if let Some((name, nicon)) = &nested {
            title = crate::spaced(name);
            icon = nicon.clone().or(icon);
        }
        text_of(n, &format!("{LEFT}/GameAssetDisplay/ItemLabel"), &title);
        let image = format!("{LEFT}/GameAssetDisplay/PortraitContainer/InsertImage");
        let face = self.portrait.as_deref().filter(|_| !self.show_icon && nested.is_none()).or(icon.as_deref()).unwrap_or(MOD_ICON);
        n.set_sprite(&image, Some(face));
        n.set_active(&format!("{image}/Icon"), false);
        n.set_active(&format!("{image}/SwitchVisualButton"), self.portrait.is_some() && nested.is_none());
        text_of(n, &format!("{image}/SwitchVisualButton/SwitchLabel"), if self.show_icon {"Portrait"} else {"Switch Icon"});
        n.set_active(&format!("{image}/PathBGImage"), target.kind == Kind::Tower && nested.is_none());
        let [a,b,c] = target.tiers;
        let path_badge = match &self.sel {
            Some(Sel::Tower { family, tier }) if family.tiers[*tier].paragon => self.text("Paragon", "Paragon"),
            Some(Sel::Tower { family, .. }) if self.is_hero(family) => format!("{} {a}", self.text("Level", "Level")),
            _ => format!("{a}-{b}-{c}"),
        };
        text_of(n, &format!("{image}/PathBGImage/PathTxt"), &path_badge);
        n.set_img_color(&format!("{LEFT}/GameAssetDisplay/PortraitContainer/InsertImage"), WHITE);
        if let Some(img) = n.find_mut(&format!("{LEFT}/GameAssetDisplay/PortraitContainer/InsertImage")).and_then(|x| x.img.as_mut()) {
            img.preserve = true;
        }
        let sel = self.sel.clone();
        match &sel {
            Some(Sel::Tower { family, tier }) => {
                let t = &family.tiers[*tier];
                let hero = self.is_hero(family);
                text_of(n, &format!("{LEFT}/GameAssetDisplay/UpgradeInfo/UpgradeName"), &self.tier_title(family, t));
                let up = t.upgrade.as_deref().map(|u| self.name_of(u)).unwrap_or_default();
                text_of(n, &format!("{LEFT}/GameAssetDisplay/UpgradeInfo/UpgradeDescription"), &up);
                n.set_active(&format!("{LEFT}/HeroLevels"), hero);
                n.set_active(&format!("{LEFT}/TowerUpgradeButtons"), !hero);
                n.set_active(&format!("{LEFT}/PathSelection"), !hero);
                if let Some((name, _)) = &nested {
                    text_of(n, &format!("{LEFT}/GameAssetDisplay/UpgradeInfo/UpgradeName"), &crate::spaced(name));
                    text_of(n, &format!("{LEFT}/GameAssetDisplay/UpgradeInfo/UpgradeDescription"), "");
                    for p in ["HeroLevels", "TowerUpgradeButtons", "PathSelection"] {
                        n.set_active(&format!("{LEFT}/{p}"), false);
                    }
                }
                text_of(n, &format!("{LEFT}/TowerUpgradeButtons/UpgradesLabel"), &self.text("Upgrades", "Upgrades"));
                text_of(n, &format!("{LEFT}/TowerUpgradeButtons/BaseTowerButton/Container/BaseTowerLbl"), &self.text("BaseTower", "Base"));
                n.set_active(&format!("{LEFT}/TowerUpgradeButtons/BaseTowerButton/Container/BaseTowerSelected"), t.tiers3() == [0, 0, 0] && !t.paragon);
                let paragon = family.tiers.iter().any(|x| x.paragon);
                n.set_active(&format!("{LEFT}/TowerUpgradeButtons/ParagonButton"), paragon);
                n.set_active(&format!("{LEFT}/TowerUpgradeButtons/ParagonButton/SelectedUpgrade"), t.paragon);
                let edited: Vec<String> = self.draft.edited().into_iter().filter(|(k, b, _)| *k == Kind::Tower && *b == family.id).map(|x| x.2).collect();
                if hero {
                    text_of(n, &format!("{LEFT}/HeroLevels/HeroTierTxt"), &self.text("HeroTier", "Hero Tier"));
                    let rows: Vec<Node> = family.tiers.iter().enumerate().filter_map(|(i, x)| {
                        let mut r = self.t_hero.clone()?;
                        r.name = format!("L{i}");
                        r.set_text("GroupLayout/LevelContainer/Text", &x.tiers3()[0].to_string());
                        r.set_text("GroupLayout/Description", &x.upgrade.as_deref().map(|u| self.name_of(u)).unwrap_or_else(|| self.name_of(&family.id)));
                        r.set_active("GroupLayout/Ability", false);
                        r.set_active("Container/HeroUpgradeSelected", i == *tier);
                        r.set_active("GroupLayout/LevelContainer/BadgeIconGold20", false);
                        r.set_active("GroupLayout/LevelContainer/BadgeIconGold", edited.contains(&x.name));
                        Some(r)
                    }).collect();
                    if let Some(h) = n.find_mut(&format!("{LEFT}/HeroLevels")) {
                        h.children.retain(|c| !c.name.starts_with('L'));
                        h.children.extend(rows);
                    }
                } else {
                    let cur = t.tiers3();
                    for (p, row) in ["TopPath", "MiddlePath", "BottomPath"].iter().enumerate() {
                        let label = [self.text("Top", "Top"), self.text("Middle", "Middle"), self.text("Bottom", "Bottom")][p].clone();
                        text_of(n, &format!("{LEFT}/PathSelection/{row}/PathTxt"), &label);
                        let buttons: Vec<Node> = (1..=5).filter_map(|k| {
                            let mut b = self.t_upgrade.clone()?;
                            b.name = format!("U{k}");
                            let up = family.upgrades.iter().find(|u| u.path == p && u.tier == k as i64);
                            let icon = up.and_then(|u| crate::ui::find_icon(&self.upgrade_icons, &u.name, &family.id, p, k - 1)
                                .or_else(|| self.upgrade_icons.get(&crate::ui::icon_key(&u.name)).cloned()));
                            b.set_sprite("UpgradeButton/UpgradeIcon", icon.as_deref());
                            b.set_active("UpgradeButton/UpgradeIcon", icon.is_some());
                            b.set_active("UpgradeButton/LevelLabel", icon.is_none());
                            b.set_text("UpgradeButton/LevelLabel", &k.to_string());
                            b.set_active("UpgradeButton/ActiveUpgrade", cur[p] >= k as i64);
                            b.set_active("UpgradeButton/AvailableUpgrade", cur[p] < k as i64);
                            b.set_active("UpgradeButton/SelectedUpgrade", cur[p] == k as i64 && !t.paragon);
                            let mut tiers = [0i64; 3];
                            tiers[p] = k as i64;
                            let name = family.tiers.iter().find(|x| x.tiers3() == tiers && !x.paragon).map(|x| x.name.clone()).unwrap_or_default();
                            b.set_active("UpgradeButton/Linked", edited.contains(&name));
                            Some(b)
                        }).collect();
                        if let Some(r) = n.find_mut(&format!("{LEFT}/PathSelection/{row}")) {
                            r.children.retain(|c| !c.name.starts_with('U'));
                            r.children.extend(buttons);
                        }
                    }
                }
            }
            Some(Sel::Simple { kind: Kind::Bloon, entity }) if self.bloon_view.is_some() => {
                // BloonViewModel.OnBind: ItemLabel = the entity's name, Icon = the bloon's icon;
                // TypeLabel = VariantLabel (TraitLabel / BossVariants.Label); the variant chips.
                text_of(n, &format!("{BLEFT}/ItemLabel"), &self.name_of(&entity.id));
                let variants = self.bloon_variants(entity);
                let label = variants.iter().find(|v| v.selected && !v.elite_toggle).map(|v| v.label.clone()).unwrap_or_default();
                text_of(n, &format!("{BLEFT}/TypeLabel"), &label);
                let face = icon.as_deref().unwrap_or(MOD_ICON);
                n.set_sprite(&format!("{BLEFT}/Icon"), Some(face));
                if let Some(img) = n.find_mut(&format!("{BLEFT}/Icon")).and_then(|x| x.img.as_mut()) {
                    img.preserve = true;
                    img.color = WHITE;
                }
                let chips: Vec<Node> = variants.iter().enumerate().filter_map(|(i, v)| {
                    let mut c = self.t_variant.clone()?;
                    c.name = format!("V{i}");
                    c.active = true;
                    c.set_sprite("Image", Some(v.icon.as_deref().unwrap_or(face)));
                    if let Some(img) = c.find_mut("Image").and_then(|x| x.img.as_mut()) {
                        img.preserve = true;
                        img.color = WHITE;
                    }
                    c.set_active("Selected", v.selected);
                    Some(c)
                }).collect();
                if let Some(t) = n.find_mut(&format!("{BLEFT}/Toggles")) {
                    t.children.retain(|c| !c.name.starts_with('V'));
                    t.children.extend(chips);
                }
            }
            Some(Sel::Simple { kind, entity }) => {
                text_of(n, &format!("{LEFT}/GameAssetDisplay/UpgradeInfo/UpgradeName"), &self.name_of(&entity.id));
                text_of(n, &format!("{LEFT}/GameAssetDisplay/UpgradeInfo/UpgradeDescription"), kind.name());
                for p in ["HeroLevels", "TowerUpgradeButtons", "PathSelection"] {
                    n.set_active(&format!("{LEFT}/{p}"), false);
                }
            }
            None => {}
        }
        // The right side: Stats, Properties, then the weapon / ability tabs.
        let mut kids: Vec<Node> = Vec::new();
        let stats: Vec<&Field> = fields.iter().filter(|f| (f.g == "Stats" || f.g == "Upgrade") && !f.is_bool()).collect();
        let props = prop_tags(&fields);
        let changed = |f: &Field| self.field_change(&target, f).is_some();
        if !stats.is_empty() {
            kids.extend(self.header("StatsHeader", &self.text("Stats", "Stats"), stats.iter().any(|f| changed(f))));
            if let Some(mut c) = self.t_params.clone() {
                c.name = "Stats".into();
                c.children = stats.iter().enumerate().filter_map(|(i, f)| self.slider(f, self.field_change(&target, f), i)).collect();
                kids.push(c);
            }
        }
        if !props.is_empty() {
            if let Some(mut c) = self.t_tags.clone() {
                c.name = "Properties".into();
                c.set_text("SectionHeader/SectionTitle", &self.text("Properties", "Properties"));
                c.set_active("SectionHeader", true);
                c.set_active("SectionHeader/ResetBtn", props.iter().any(|(f, _)| changed(f)));
                for (i, (f, bit)) in props.iter().enumerate() {
                    let ch = self.field_change(&target, f);
                    let (on, label) = match bit {
                        Some((b, key)) => {
                            let v = match ch.map(|c| &c.value) { Some(Amount::Num(n)) => *n as i64, _ => f.v.as_i64().unwrap_or(0) };
                            (v & b != 0, self.label(key))
                        }
                        None => (match ch.map(|c| &c.value) { Some(Amount::Bool(b)) => *b, _ => f.v.as_bool() == Some(true) }, self.label(&f.l)),
                    };
                    c.children.extend(self.tag(format!("G{i}"), &label, on, ch.map(|c| c.reach), f.x.is_some()));
                }
                kids.push(c);
            }
        }
        let (weapons, abilities) = match &sel {
            Some(Sel::Tower { family, tier }) => (family.tiers[*tier].weapons.clone(), family.tiers[*tier].abilities.clone()),
            _ => (Vec::new(), Vec::new()),
        };
        // The sub-tower tab (TowerViewModel.BuildTabsIfApplicable @0x180743840): a third tab, after
        // the weapons' and abilities', when TowerCatalogService.GetSubTowers lists any.
        let subs = match &sel {
            Some(Sel::Tower { family, tier }) => family.tiers[*tier].sub_towers.clone(),
            _ => Vec::new(),
        };
        let sub_tabs = usize::from(!subs.is_empty() && self.t_secondary.is_some());
        let tabs = weapons.len() + abilities.len() + sub_tabs;
        if tabs > 0 {
            let tab = self.tab.min(tabs - 1);
            let sub_tab = sub_tabs == 1 && tab == tabs - 1;
            if let Some(mut tg) = self.t_tabs.clone() {
                tg.name = "Tabs".into();
                let weapon_tab = tab < weapons.len();
                let tab_nodes: Vec<Node> = [(0, weapons.len(), "Weapons"), (weapons.len(), abilities.len(), "Abilities"), (weapons.len() + abilities.len(), sub_tabs, "SubTowers")].into_iter().filter_map(|(i,count,label)| {
                    if count == 0 { return None; }
                    let mut t = self.t_tab.clone()?;
                    t.name = format!("Tab{i}");
                    t.set_text("Text", &self.text(label, if label == "SubTowers" { "Sub Towers" } else { label }));
                    t.set_active("BgSelected", (i..i+count).contains(&tab));
                    t.set_active("Pip", false);
                    Some(t)
                }).collect();
                if let Some(t) = tg.find_mut("Tabs") {
                    t.children = tab_nodes;
                }
                let group = if sub_tab { String::new() } else if tab < weapons.len() { format!("w{tab}") } else { format!("a{}", tab - weapons.len()) };
                let tab_fields: Vec<&Field> = fields.iter().filter(|f| !sub_tab && f.g == group).collect();
                let mut main = Vec::new();
                // Group all selectable models under their own tab, keeping the catalog's
                // absolute index for edits and resets even when weapons share a name.
                let indices = if weapon_tab { 0..weapons.len() } else { weapons.len()..tabs - sub_tabs };
                if !sub_tab && indices.len() > 1 && let Some(mut list) = self.t_tags.clone() {
                    list.name = "Choices".into();
                    list.set_active("SectionHeader", false);
                    for i in indices {
                        let (index, title) = if weapon_tab {
                            (i, weapons[i].name.as_deref().filter(|s| !s.is_empty()).unwrap_or("Weapon"))
                        } else {
                            let j = i - weapons.len();
                            (j, abilities[j].name.as_deref().filter(|s| !s.is_empty()).unwrap_or("Ability"))
                        };
                        let label = format!("{}. {}", index+1, crate::spaced(title));
                        if let Some(mut choice) = self.tag(format!("Choice{i}"), &label, i == tab, None, false) {
                            choice.set_active("EditParameterBtn", false);
                            list.children.push(choice);
                        }
                    }
                    main.push(list);
                }
                if sub_tab && let (Some(row), Some(mut list)) = (self.t_secondary.clone(), self.t_tags.clone()) {
                    // One ModEditorSecondaryItem per sub-tower (TowerViewModel.AddSubTowerItem
                    // @0x180734510: its name, DisplayIconFor's icon). Clicking one opens it nested
                    // in the same editor (its JumpTo, <>c__DisplayClass229_0.<AddSubTowerItem>b__0
                    // @0x180760160, ObjectViewModel.NestedIn); entity_click's enter_nested.
                    let host_icon = match &sel { Some(Sel::Tower { family, .. }) => self.catalog.as_ref().and_then(|c| c.towers.iter().find(|t| t.id == family.id)).and_then(|t| t.icon.clone()), _ => None };
                    list.name = "SubTowers".into();
                    list.set_active("SectionHeader", false);
                    list.children.clear();
                    for (i, st) in subs.iter().enumerate() {
                        let mut k = row.clone();
                        k.name = format!("Sub{i}");
                        k.set_text("ItemName", &crate::spaced(st.name.as_deref().unwrap_or("")));
                        k.set_sprite("Icon", Some(st.icon.clone().or_else(|| host_icon.clone()).as_deref().unwrap_or(MOD_ICON)));
                        if let Some(img) = k.find_mut("Icon").and_then(|x| x.img.as_mut()) {
                            img.preserve = true;
                            img.color = WHITE;
                        }
                        for b in ["Selected", "BG/UpdatedState", "BG/BehaviourOffState", "BG/DisabledState", "DisabledState", "RemoveButton", "Pip", "ResetBtn"] {
                            k.set_active(b, false);
                        }
                        list.children.push(k);
                    }
                    main.push(list);
                }
                let title = if sub_tab { String::new() } else if tab < weapons.len() { self.text("WeaponParameters", "Weapon Parameters") } else { self.text("AbilityParameters", "Ability Parameters") };
                if !sub_tab {
                    main.extend(self.header("TabHeader", &title, tab_fields.iter().any(|f| changed(f))));
                }
                if let Some(mut c) = self.t_params.clone().filter(|_| !sub_tab) {
                    c.name = "TabParams".into();
                    c.children = tab_fields.iter().filter(|f| !f.is_bool()).enumerate().filter_map(|(i, f)| self.slider(f, self.field_change(&target, f), i)).collect();
                    main.push(c);
                }
                if tab_fields.iter().any(|f| f.is_bool()) && let Some(mut c) = self.t_tags.clone() {
                    c.name = "Options".into();
                    c.set_active("SectionHeader", false);
                    for (i, f) in tab_fields.iter().filter(|f| f.is_bool()).enumerate() {
                        let change = self.field_change(&target, f);
                        let on = match change.map(|c| &c.value) {
                            Some(Amount::Bool(b)) => *b,
                            _ => f.v.as_bool() == Some(true),
                        };
                        c.children.extend(self.tag(format!("G{i}"), &self.label(&f.l), on, change.map(|c| c.reach), f.x.is_some()));
                    }
                    main.push(c);
                }
                if let Some(w) = weapons.get(tab) {
                    // Effects: the ready-made options (seeds) for this weapon's projectile / itself.
                    if let Some(mut c) = self.t_tags.clone() {
                        c.name = "Effects".into();
                        c.set_text("SectionHeader/SectionTitle", &self.text("Effects", "Effects"));
                        c.set_active("SectionHeader", true);
                        c.set_active("SectionHeader/ResetBtn", self.draft.seeds.iter().any(|s| s.target.name == target.name && (Some(&s.segs) == w.projectile.as_ref() || s.segs == w.seg)));
                        for (i, (seed, segs, present)) in self.seed_slots(w).into_iter().enumerate() {
                            let ch = self.draft.seed_for(&target.name, &segs, &seed);
                            let on = match ch.map(|c| c.action) { Some(pkg::SeedAction::Remove) => false, Some(_) => true, None => present };
                            c.children.extend(self.tag(format!("E{i}"), &self.seed_label(&seed), on, ch.map(|c| c.reach), segs.is_empty()));
                        }
                        main.push(c);
                    }
                }
                if let Some(m) = tg.find_mut("MainSectionContent") {
                    m.children = main;
                }
                kids.push(tg);
            }
        }
        // The bloon view's children (ModEditorChildrenContainer / ModEditorChildCard): one card per
        // child bloon with how many, read-only (AddChild, the +/- amount, delete and undo hidden).
        if let Some(Sel::Simple { kind: Kind::Bloon, entity }) = &sel {
            if let (false, Some(mut box_), Some(card)) = (entity.children.is_empty(), self.t_children.clone(), self.t_child.clone()) {
                box_.name = "Children".into();
                box_.set_text("SectionHeader/SectionTitle", &self.text("Children", "Children"));
                box_.set_active("SectionHeader/ResetBtn", false);
                box_.set_active("AddChildButton", false);
                let mut groups: Vec<(String, usize)> = Vec::new();
                for c in &entity.children {
                    match groups.iter_mut().find(|(id, _)| id == c) {
                        Some(g) => g.1 += 1,
                        None => groups.push((c.clone(), 1)),
                    }
                }
                let icon_of = |id: &str| self.catalog.as_ref().and_then(|c| c.bloons.iter().find(|b| b.id == id)).and_then(|b| b.icon.clone());
                for (i, (id, count)) in groups.iter().enumerate() {
                    let mut k = card.clone();
                    k.name = format!("C{i}");
                    k.set_text("ChildLabel", &self.name_of(id));
                    k.set_sprite("ChildIcon", Some(icon_of(id).as_deref().unwrap_or(MOD_ICON)));
                    if let Some(img) = k.find_mut("ChildIcon").and_then(|x| x.img.as_mut()) {
                        img.preserve = true;
                        img.color = WHITE;
                    }
                    for b in ["DeleteButton", "UndoButton", "EditAmountLayout/RemoveButton", "EditAmountLayout/AddBtn"] {
                        k.set_active(b, false);
                    }
                    k.set_text("EditAmountLayout/AmountText", &count.to_string());
                    box_.children.push(k);
                }
                kids.push(box_);
            }
            // Visual states (ModEditorVisualStatesContainer / Card): ComponentFieldGroupBuilder.
            // SpawnVisualStatesGroup (@0x1806e5760), a card per damageDisplayStates entry
            // (BloonViewModel.ExtractVisualStates @0x1806d6f10); BindVisualStateCard (@0x1806e3570)
            // shows healthPercent in AmountText as "{0:F0}%" of x100. Read-only: AddStateButton,
            // SwitchVisualButton, +/-, delete and undo hidden (no state edits in the draft yet).
            if let (false, Some(mut box_), Some(card)) = (entity.states.is_empty(), self.t_states.clone(), self.t_state.clone()) {
                box_.name = "VisualStates".into();
                box_.set_text("SectionHeader/SectionTitle", &self.text("VisualStates", "Visual States"));
                box_.set_active("SectionHeader/ResetBtn", false);
                box_.set_active("AddStateButton", false);
                for (i, s) in entity.states.iter().enumerate() {
                    let mut k = card.clone();
                    k.name = format!("S{i}");
                    let icon = s.sprite.clone().or_else(|| entity.icon.clone());
                    k.set_sprite("VisualState/StateIcon", Some(icon.as_deref().unwrap_or(MOD_ICON)));
                    if let Some(img) = k.find_mut("VisualState/StateIcon").and_then(|x| x.img.as_mut()) {
                        img.preserve = true;
                        img.color = WHITE;
                    }
                    for b in ["VisualState/StatesContainer/UpdatedState", "VisualState/StatesContainer/BehaviourOffState",
                              "VisualState/SwitchVisualButton", "VisualState/DeleteButton", "VisualState/UndoButton",
                              "HealthParameter/Container/UpdatedState", "HealthParameter/Container/BehaviourOffState",
                              "HealthParameter/RemoveButton", "HealthParameter/AddBtn"] {
                        k.set_active(b, false);
                    }
                    k.set_text("HealthParameter/AmountText", &format!("{:.0}%", s.health as f32 * 100.0));
                    box_.children.push(k);
                }
                kids.push(box_);
            }
        }
        if kids.is_empty() {
            let mut msg = text_node("Nothing", 60.0);
            msg.le_pref = vec2(2000.0, 200.0);
            if let Some(t) = &mut msg.txt {
                t.text = "BTD6's editor shows nothing to change here.".into();
            }
            kids.push(msg);
        }
        if let Some(e) = n.find_mut(EDITS) {
            e.children = kids;
        }
    }

    /// A weapon's seed slots: (seed, trail to the slot's owner, whether it holds one now).
    fn seed_slots(&self, w: &pkg::Weapon) -> Vec<(String, Vec<(String, String)>, bool)> {
        let Some(c) = &self.catalog else { return Vec::new() };
        let mut out = Vec::new();
        let proj = w.projectile.clone().unwrap_or_default();
        for s in &c.seeds.projectile {
            out.push((s.clone(), proj.clone(), w.has.contains(s)));
        }
        for s in &c.seeds.weapon {
            out.push((s.clone(), w.seg.clone(), w.has.contains(s)));
        }
        let now = w.emission.as_deref().and_then(|t| EMISSION_TYPES.iter().find(|(ty, _)| *ty == t)).map(|x| x.1);
        for s in &c.seeds.emission {
            out.push((s.clone(), w.seg.clone(), now == Some(s.as_str())));
        }
        out
    }
    fn slot_member(seed: &str) -> &'static str {
        if seed.starts_with("emission.") { "emission" } else { "behaviors" }
    }

    fn bind_param(&mut self, n: &mut Node) {
        let Some(p) = self.param.clone() else {
            n.set_active(PARAM, false);
            return;
        };
        n.set_active(PARAM, true);
        n.set_active(&format!("{PARAM}/Panel/LinkedChangesGroup"), false);
        let toggle = p.field.is_bool();
        n.set_active(PV, !toggle);
        n.set_active(PT, toggle);
        let label = self.label(&p.field.l);
        if toggle {
            text_of(n, &format!("{PT}/ParameterInfo/ParameterLabel"), &label);
            n.set_active(&format!("{PT}/ParameterInfo/ParameterIcon"), false);
            text_of(n, &format!("{PT}/ParameterInfo/LinkTypeGroup/LinkedState/CascadeTag/TagLabel"), &self.reach_name(p.reach));
            n.set_sprite(&format!("{PT}/ParameterInfo/LinkTypeGroup/LinkedState/CascadeTag/Icon"), Some(p.reach.icon()));
            n.set_active(&format!("{PT}/ParameterInfo/LinkTypeGroup/UpdatedState"), false);
            text_of(n, &format!("{PT}/Bottom/OriginalStateGroup/OriginalStateLabel"), &self.text("OgState", "OG state"));
            let base = p.field.v.as_bool() == Some(true);
            text_of(n, &format!("{PT}/Bottom/OriginalStateGroup/OriginalState/OriginalValueTxt"), if base { "On" } else { "Off" });
            let now = p.text == "true";
            if let Some(b) = n.find_mut(&format!("{PT}/Bottom/Toggle/BtnOn")) {
                b.rt.pos.x = if now { 60.0 } else { -60.0 };
            }
            return;
        }
        text_of(n, &format!("{PV}/ParameterInfo/ParameterHeader/ParameterLabel"), &label);
        for x in ["Options", "InfoBtn"] {
            n.set_active(&format!("{PV}/ParameterInfo/ParameterHeader/FieldLink/{x}"), false);
        }
        // (LinkBtn opens the Linked changes panel, ParameterModListPanel.)
        n.set_active(&format!("{PV}/ParameterInfo/ParameterHeader/FieldLink/LinkBtn"), true);
        n.set_active(&format!("{PV}/ParameterInfo/LinkTypeGroup/LinkedState"), false);
        n.set_active(&format!("{PV}/ParameterInfo/LinkTypeGroup/UpdatedState"), false);
        n.set_active(&format!("{PV}/ParameterInfo/LinkTypeGroup/LinkTypeBtn"), true);
        n.set_active(&format!("{PV}/ParameterInfo/LinkTypeGroup/ModOPBtn"), true);
        text_of(n, &format!("{PV}/ParameterInfo/LinkTypeGroup/LinkTypeBtn/LinkTypeLabel"), &self.reach_name(p.reach));
        n.set_sprite(&format!("{PV}/ParameterInfo/LinkTypeGroup/LinkTypeBtn/LinkTypeIcon"), Some(p.reach.icon()));
        text_of(n, &format!("{PV}/ParameterInfo/LinkTypeGroup/ModOPBtn/LinkTypeLabel"), &p.op.label());
        text_of(n, &format!("{PV}/Bottom/OriginalValueGroup/OriginalValueLabel"), &self.text("OgValue", "OG value"));
        text_of(n, &format!("{PV}/Bottom/OriginalValueGroup/OriginalValue/OriginalValueTxt"), &Self::value_text(&p.field, p.field.number()));
        let caret = if self.focus == Some(Focus::Value) && (get_time() * 2.0) as i64 % 2 == 0 { "|" } else { "" };
        text_of(n, &format!("{PV}/Bottom/EditableValueGroup/ParameterAmount/Text Area/ParameterAmountTxt"), &format!("{}{caret}", p.text));
        n.set_active(&format!("{PV}/Bottom/EditableValueGroup/ParameterEmptyState"), false);
        text_of(n, &format!("{PV}/Bottom/ValueModifiedGroup/ValueModifiedLabel"), &self.text("ModChange", "Change:"));
        let result = p.text.trim().parse::<f64>().ok().map(|v| Self::value_text(&p.field, p.op.apply(p.field.number(), v))).unwrap_or_else(|| "?".into());
        text_of(n, &format!("{PV}/Bottom/ValueModifiedGroup/ValueModifiedTxt"), &result);
    }

    /// The changes that land on field `f` of `target` (indices into the draft's changes): its own,
    /// and a Cascade All change on the same slot of a lower tier of the family (ModifierRule
    /// AllDescendants: `minTiers`) or of another variant of the bloon's base. A slot is matched
    /// across tiers by its group, label and member (each tier's nodes have their own guids).
    fn linked(&self, target: &Target, f: &Field) -> Vec<usize> {
        let slot = |c: &Change| -> Option<(String, String, String)> {
            let fam = self.families.get(&c.target.base)?;
            let x = fam.tier_named(&c.target.name)?.fields.iter().find(|x| x.k == c.key)?;
            Some((x.g.clone(), x.l.clone(), x.p.clone()))
        };
        let want = (f.g.clone(), f.l.clone(), f.p.clone());
        self.draft.changes.iter().enumerate().filter(|(_, c)| {
            if c.target.kind != target.kind || c.target.base != target.base {
                return false;
            }
            if c.target.name == target.name {
                return c.key == f.k;
            }
            if c.reach != Reach::CascadeAll {
                return false;
            }
            match target.kind {
                Kind::Tower => (0..3).all(|i| c.target.tiers[i] <= target.tiers[i]) && slot(c) == Some(want.clone()),
                _ => c.field == f.p && self.field_label(c) == self.label(&f.l),
            }
        }).map(|(i, _)| i).collect()
    }
    /// ComponentViewUi.TierPath (VERIFIED-DECOMP @0x1806f17d0): the tiers joined by "-", a
    /// Paragon "5-5-5", nothing for other entities.
    fn tier_path(t: &Target) -> String {
        if t.kind != Kind::Tower {
            return String::new();
        }
        if t.name.ends_with("-Paragon") {
            return "5-5-5".into();
        }
        t.tiers.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("-")
    }
    /// ModLayerEntryExtensions.OpText (VERIFIED-DECOMP @0x1807a7870): "= v", "x v", "+ v" / "- v".
    fn op_text(f: &Field, c: &Change) -> String {
        match (&c.value, c.op) {
            (Amount::Bool(b), _) => format!("= {}", if *b { "On" } else { "Off" }),
            (Amount::Num(v), Op::Set) => format!("= {}", Self::value_text(f, *v)),
            (Amount::Num(v), Op::Mul) => format!("x {}", Self::value_text(f, *v)),
            (Amount::Num(v), Op::Add) => format!("{} {}", if *v < 0.0 { "-" } else { "+" }, Self::value_text(f, v.abs())),
        }
    }
    /// ParameterModListPanelView.ShowField / RefreshSummary / BindRow (@0x180730160, @0x18072fdb0,
    /// @0x18072f370) and LinkedModRowView.Bind (@0x18072d520): the field on top, then one row per
    /// change on it (label, ValueX of its op text, amount, tier path, link type).
    fn bind_links(&mut self, n: &mut Node) {
        let open = self.links && self.param.is_some();
        n.set_active(LP, open);
        if !open {
            return;
        }
        let p = self.param.clone().unwrap();
        let f = &p.field;
        let label = self.label(&f.l);
        let list = self.linked(&p.target, f);
        text_of(n, &format!("{LSEL}/Container/ParameterLabel"), &label);
        text_of(n, &format!("{LSEL}/Container/InsertIcon/PathTxt"), &Self::tier_path(&p.target));
        n.set_active(&format!("{LSEL}/Container/InsertIcon/InstaIcon"), false);
        let now = p.text.trim().parse::<f64>().ok().map(|v| Self::value_text(f, p.op.apply(f.number(), v))).unwrap_or_else(|| p.text.clone());
        text_of(n, &format!("{LSEL}/Container/ParameterAmount/ParameterAmountTxt"), &now);
        text_of(n, &format!("{LSEL}/Container/Buttons/OriginalValueGroup/OriginalValue/OriginalValueTxt"), &Self::value_text(f, f.number()));
        text_of(n, &format!("{LSEL}/Container/ModUpdatedState/UpdatedTag/TagLabel"), &self.reach_name(p.reach));
        n.set_sprite(&format!("{LSEL}/Container/ModUpdatedState/UpdatedTag/LinkTypeIcon"), Some(p.reach.icon()));
        n.set_active(&format!("{LSEL}/ButtonContainer"), false);
        let preview = if list.is_empty() {
            self.text("NoModsOnThisParameter", "No mods on this parameter.")
        } else {
            self.text("XModSOnThisParameter", "{0} mod(s) on this parameter.").replace("{0}", &list.len().to_string())
        };
        let value_x = self.text("ValueX", "value {0}");
        let rows: Vec<Node> = list.iter().enumerate().filter_map(|(i, &ci)| {
            let c = &self.draft.changes[ci];
            let mut r = self.t_link.clone()?;
            r.name = format!("L{i}");
            r.set_text("Container/ParameterLabel", &self.field_label(c));
            r.set_text("Container/ModificationsTxt", &value_x.replace("{0}", &Self::op_text(f, c)));
            r.set_text("Container/ParameterAmount/ParameterAmountTxt", &match &c.value { Amount::Num(v) => Self::value_text(f, *v), Amount::Bool(b) => b.to_string() });
            r.set_text("Container/InsertIcon/PathTxt", &Self::tier_path(&c.target));
            r.set_active("Container/InsertIcon/InstaIcon", false);
            r.set_text("Container/ModLinkedState/LinkedTag/TagLabel", &self.reach_name(c.reach));
            r.set_sprite("Container/ModLinkedState/LinkedTag/LinkTypeIcon", Some(c.reach.icon()));
            r.set_active("Container/Buttons/OriginalValueGroup/OriginalValue", false);
            r.set_active("ButtonContainer", false);
            Some(r)
        }).collect();
        if let Some(c) = n.find_mut(LLIST) {
            c.children.truncate(1);
            c.children.extend(rows);
        }
        text_of(n, &format!("{LLIST}/ChangesPreview/PreviewTxt"), &preview);
    }
    /// A click while the Linked changes panel is open: a row's reset takes that change back, a
    /// row opens its entity (JumpToSource), Cancel / Confirm / outside close the panel.
    fn links_click(&mut self, n: &Node, at: Vec2) {
        let hit = |p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        let Some(p) = self.param.clone() else { self.links = false; return };
        let list = self.linked(&p.target, &p.field);
        for (i, &ci) in list.iter().enumerate() {
            let row = format!("{LLIST}/L{i}");
            if hit(&format!("{row}/Container/Buttons/OriginalValueGroup/ResetBtn")) {
                let c = self.draft.changes[ci].clone();
                self.draft.remove_change(&c.target.name, &c.key);
                if c.target.name == p.target.name {
                    self.param = None;
                    self.links = false;
                }
                self.confirm_leave = false;
                self.dirty = true;
                self.rebuild = true;
                return;
            }
            if hit(&row) {
                let c = &self.draft.changes[ci];
                if c.target.name != p.target.name {
                    self.links = false;
                    self.param = None;
                    self.open_change(ci);
                }
                return;
            }
        }
        if !hit(&format!("{LP}/Panel")) || hit(&format!("{LP}/Panel/Buttons/CancelButton")) || hit(&format!("{LP}/Panel/Buttons/ConfirmButton")) {
            self.links = false;
        }
    }

    /// ComponentRoundSetView, read-only (RoundSetComponentView.BindHeader / BindRail / BindDetail):
    /// the set's name and round count, the rail of rounds, the selected round's groups (bloon, count,
    /// start to end) and its length. Not yet: RBE / income tiles, the lane timeline, the inspector
    /// and every edit (add / duplicate / delete rounds, groups).
    fn bind_round(&mut self, n: &mut Node) {
        let Some((si, ri)) = self.round_sel else { return };
        let Some((id, rounds)) = self.round_sets.as_ref().and_then(|v| v.get(si)).cloned() else { return };
        let ri = ri.min(rounds.len().saturating_sub(1));
        text_of(n, &format!("{RV}/HeaderRow/TitleBlock/NameRow/NameLabel"), &crate::spaced(&id));
        n.set_active(&format!("{RV}/HeaderRow/TitleBlock/NameRow/RenameBtn"), false);
        text_of(n, &format!("{RV}/HeaderRow/TitleBlock/ModNameLabel"), "");
        text_of(n, &format!("{RV}/HeaderRow/TitleBlock/SubLineLabel"), &format!("{} rounds", rounds.len()));
        n.set_active(&format!("{RV}/HeaderRow/Stats"), false);
        text_of(n, &format!("{RV}/Body/Rail/Layout/RailHeader/RoundCountPill/RoundCountLabel"), &rounds.len().to_string());
        n.set_active(&format!("{RV}/Body/Rail/Layout/RailFooter"), false);
        let gold = Color::from_rgba(255, 220, 90, 255);
        let rows: Vec<Node> = (0..rounds.len()).map(|i| {
            let mut t = text_node(&format!("R{i}"), 44.0);
            place(&mut t, vec2(0.0, 1.0), vec2(0.0, 1.0), vec2(30.0, -(i as f32) * 64.0 - 8.0), vec2(500.0, 60.0));
            t.set_text("", &format!("Round {}", i + 1));
            if i == ri {
                t.set_text_color("", gold);
            }
            t
        }).collect();
        if let Some(c) = n.find_mut(&format!("{RV}/Body/Rail/Layout/RoundsScroll/Viewport/Content")) {
            c.layout = None;
            c.rt.size.y = rounds.len() as f32 * 64.0 + 16.0;
            c.children = rows;
        }
        let groups = rounds.get(ri).cloned().unwrap_or_default();
        text_of(n, &format!("{RV}/Body/Detail/Layout/DetailHeader/RoundTitleLabel"), &format!("Round {}", ri + 1));
        let end = groups.iter().map(|g| g.start + g.duration).fold(0.0, f64::max);
        text_of(n, &format!("{RV}/Body/Detail/Layout/DetailHeader/DurationPill/DurationLabel"), &format!("{:.1}s", end));
        n.set_active(&format!("{RV}/Body/Detail/Layout/DetailHeader/RbePill"), false);
        n.set_active(&format!("{RV}/Body/Detail/Layout/Timeline/AddGroup"), false);
        n.set_active(&format!("{RV}/Body/Detail/Layout/InspectorRoot"), false);
        n.set_active(&format!("{RV}/Body/Detail/Layout/EmptyState"), groups.is_empty());
        let lanes: Vec<Node> = groups.iter().enumerate().map(|(i, g)| {
            let mut t = text_node(&format!("G{i}"), 40.0);
            place(&mut t, vec2(0.0, 1.0), vec2(0.0, 1.0), vec2(30.0, -(i as f32) * 58.0 - 8.0), vec2(1600.0, 56.0));
            t.set_text("", &format!("{} x{}   {:.2}s - {:.2}s", crate::spaced(&g.bloon), g.count, g.start, g.start + g.duration));
            t
        }).collect();
        if let Some(v) = n.find_mut(&format!("{RV}/Body/Detail/Layout/Timeline/LanesScroll/Viewport")) {
            let mut lanes_node = Node::from_json(&serde_json::json!({"name": "Lanes", "active": true}));
            place(&mut lanes_node, vec2(0.0, 1.0), vec2(0.0, 1.0), Vec2::ZERO, vec2(1700.0, groups.len() as f32 * 58.0 + 16.0));
            lanes_node.children = lanes;
            v.children.retain(|c| c.name != "Lanes");
            v.children.push(lanes_node);
        }
    }
    fn round_click(&mut self, n: &Node, at: Vec2) {
        let Some((si, _)) = self.round_sel else { return };
        let count = self.round_sets.as_ref().and_then(|v| v.get(si)).map_or(0, |(_, r)| r.len());
        if let Some(i) = (0..count).find(|i| n.rect(&format!("{RV}/Body/Rail/Layout/RoundsScroll/Viewport/Content/R{i}")).is_some_and(|r| r.contains(at))) {
            self.round_sel = Some((si, i));
            self.scroll[2] = 0.0;
            self.rebuild = true;
        }
    }

    fn bind_side(&mut self, n: &mut Node) {
        n.set_active(SIDE, self.side);
        if !self.side || !self.rebuild {
            return;
        }
        text_of(n, &format!("{SIDE}/TopGroup/Header"), &self.text("ModList", "Mod List"));
        let count = self.draft.changes.len() + self.draft.seeds.len();
        text_of(n, &format!("{SIDE}/TopGroup/ModsListed/ModsAmountTxt"), &count.to_string());
        let mut lines: Vec<(String, Color)> = Vec::new();
        let head = Color::from_rgba(255, 220, 90, 255);
        let grey = Color::new(0.75, 0.78, 0.82, 1.0);
        let bad = Color::from_rgba(255, 176, 92, 255);
        lines.push(("Your changes".into(), head));
        let edit_color = Color::from_rgba(135, 222, 255, 255);
        for c in &self.draft.changes {
            let (who, _) = self.entity_face(c.target.kind, &c.target.base, &c.target.name);
            let label = self.field_label(c);
            let v = match &c.value { Amount::Num(v) => format!("{} {}", c.op.label(), (v * 10000.0).round() / 10000.0), Amount::Bool(b) => if *b { "On".into() } else { "Off".into() } };
            lines.push((format!("Edit {who} \u{b7} {label}: {v} ({})", self.reach_name(c.reach)), edit_color));
        }
        for s in &self.draft.seeds {
            let (who, _) = self.entity_face(s.target.kind, &s.target.base, &s.target.name);
            let what = match s.action { pkg::SeedAction::Add => "added", pkg::SeedAction::Remove => "removed", pkg::SeedAction::Retype => "set" };
            lines.push((format!("{who} \u{b7} {} {what} ({})", self.seed_label(&s.seed), self.reach_name(s.reach)), WHITE));
        }
        if count == 0 {
            lines.push(("No changes yet: pick something to change.".into(), grey));
        }
        lines.push(("What it changes in the game".into(), head));
        let running = self.imports_at_save.is_some();
        match (&self.summary, running) {
            (_, true) => lines.push(("Checking with the importer...".into(), grey)),
            (None, false) => lines.push(((if self.saved.is_some() { "Not imported yet." } else { "Save to see what it changes." }).into(), grey)),
            (Some(s), false) => {
                if !s.current || self.dirty {
                    lines.push(("(From the last save: save again to update.)".into(), grey));
                }
                if s.imported {
                    for (path, before, after) in &s.changes {
                        lines.push((format!("{}: {}", pkg::describe_path(path), change_text(before, after)), WHITE));
                    }
                } else {
                    lines.push(("Can't apply yet:".into(), bad));
                    for w in &s.why {
                        lines.push((w.clone(), grey));
                    }
                }
            }
        }
        let rows: Vec<Node> = lines.into_iter().enumerate().filter_map(|(i, (text, color))| {
            let mut r = self.t_row.clone()?;
            r.name = format!("R{i}");
            r.set_text("ModListLabel", &text);
            r.set_text_color("ModListLabel", color);
            let lines = 1 + text.chars().count() / 34;
            r.le_pref = vec2(-1.0, 68.0 * lines as f32 + 28.0);
            r.rt.size.y = r.le_pref.y;
            if let Some(t) = r.find_mut("ModListLabel") {
                t.rt.amin = Vec2::ZERO;
                t.rt.amax = Vec2::ONE;
                t.rt.size = vec2(-30.0, -10.0);
                t.rt.pos = Vec2::ZERO;
                if let Some(t) = &mut t.txt {
                    t.wrap = true;
                    t.auto = true;
                    t.min = 38.0;
                    t.max = 58.0;
                    t.h = 1;
                }
            }
            Some(r)
        }).collect();
        if let Some(c) = n.find_mut(SIDE_LIST) {
            c.children = rows;
        }
    }

    fn field_label(&self, c: &Change) -> String {
        let fam = if c.target.kind == Kind::Tower { self.families.get(&c.target.base) } else { None };
        let tier = fam.and_then(|f| f.tier_named(&c.target.name));
        let nested = tier.and_then(|t| pkg::find_nested(&t.sub_towers, &|s| s.fields.iter().any(|f| f.k == c.key)).and_then(|p| Self::nested_at(&t.sub_towers, &p)))
            .and_then(|s| s.fields.iter().find(|f| f.k == c.key));
        let field = tier.and_then(|t| t.fields.iter().find(|f| f.k == c.key)).or(nested)
            .or_else(|| self.catalog.as_ref().and_then(|cat| cat.bloons.iter().chain(&cat.powers).chain(&cat.knowledge).flat_map(|e| &e.fields).find(|f| f.k == c.key)));
        field.map(|f| self.label(&f.l)).unwrap_or_else(|| crate::spaced(&c.field))
    }

    // ---- nested sub-towers -------------------------------------------------------------------------
    /// The sub-tower `path` (indices through the sub-tower lists) below `subs`.
    fn nested_at<'a>(subs: &'a [pkg::SubTower], path: &[usize]) -> Option<&'a pkg::SubTower> {
        let (first, rest) = path.split_first()?;
        let s = subs.get(*first)?;
        if rest.is_empty() { Some(s) } else { Self::nested_at(&s.sub_towers, rest) }
    }
    /// The tower view of sub-tower `index` of the shown tower view: a one-tier family whose tier
    /// keeps the host tier's name / guid / tiers (the entity every change lands on) and carries the
    /// sub-tower's own fields, weapons, abilities and sub-towers (segments start at the host node).
    fn nested_sel(host: &Sel, index: usize) -> Option<Sel> {
        let Sel::Tower { family, tier } = host else { return None };
        let t = family.tiers.get(*tier)?;
        let s = t.sub_towers.get(index).filter(|s| s.openable())?;
        let view = Tier {
            name: t.name.clone(), guid: t.guid.clone(), tiers: t.tiers.clone(), paragon: t.paragon, fields: s.fields.clone(),
            weapons: s.weapons.clone(), abilities: s.abilities.clone(), sub_towers: s.sub_towers.clone(), upgrade: None,
            nested: Some((s.name.clone().unwrap_or_default(), s.icon.clone().or_else(|| t.nested.as_ref().and_then(|n| n.1.clone())))),
        };
        Some(Sel::Tower { family: Family { id: family.id.clone(), tiers: vec![view], upgrades: Vec::new() }, tier: 0 })
    }
    /// JumpTo: opens sub-tower `index` nested in this view, keeping the way back.
    fn enter_nested(&mut self, index: usize) -> bool {
        let Some(next) = self.sel.as_ref().and_then(|s| Self::nested_sel(s, index)) else { return false };
        if let Some(cur) = self.sel.replace(next) {
            self.nest.push((cur, self.tab));
        }
        self.tab = 0;
        self.param = None;
        self.scroll[1] = 0.0;
        self.scroll[2] = 0.0;
        self.rebuild = true;
        true
    }
    /// The nested view's way back (the entity view's back button): to the view it was opened from.
    fn leave_nested(&mut self) -> bool {
        let Some((sel, tab)) = self.nest.pop() else { return false };
        self.sel = Some(sel);
        self.tab = tab;
        self.param = None;
        self.scroll[1] = 0.0;
        self.scroll[2] = 0.0;
        self.rebuild = true;
        true
    }
    /// Opens the sub-tower(s) at `path` from the host tower view just opened.
    fn enter_nested_path(&mut self, path: &[usize]) {
        for i in path {
            if !self.enter_nested(*i) {
                break;
            }
        }
    }

    // ---- actions ----------------------------------------------------------------------------------
    fn open_entity(&mut self, tile: &Tile) {
        self.round_sel = None;
        self.nest.clear();
        let sel = match tile.kind {
            Kind::Tower => self.family(&tile.id).map(|family| Sel::Tower { family, tier: 0 }),
            kind => {
                let c = self.catalog.as_ref();
                let list = match kind { Kind::Bloon => c.map(|c| &c.bloons), Kind::Power => c.map(|c| &c.powers), _ => c.map(|c| &c.knowledge) };
                list.and_then(|l| l.iter().find(|e| e.id == tile.id)).cloned().map(|entity| Sel::Simple { kind, entity })
            }
        };
        if let Some(sel) = sel {
            self.sel = Some(sel);
            self.view = View::Entity;
            self.tab = 0;
            self.scroll[1] = 0.0;
            self.scroll[2] = 0.0;
            self.param = None;
            self.rebuild = true;
        }
    }
    /// Drafts identify upgrades by upgrade ID. Resolve the tower and tier from the catalog.
    fn open_edited_entity(&mut self, kind: Kind, base: &str, name: &str) -> bool {
        let kind = if kind == Kind::Upgrade { Kind::Tower } else { kind };
        let mut tower = base.to_owned();
        let mut tier_index = None;
        let locate = |family: &Family| family.tiers.iter().position(|t| {
            t.name == name || t.upgrade.as_deref() == Some(name)
        });
        if kind == Kind::Tower {
            tier_index = self.family(base).as_ref().and_then(locate);
            if tier_index.is_none() {
                let ids: Vec<_> = self.catalog.iter().flat_map(|c| &c.towers).map(|t| t.id.clone()).collect();
                for id in ids {
                    if let Some(i) = self.family(&id).as_ref().and_then(locate) {
                        tower = id;
                        tier_index = Some(i);
                        break;
                    }
                }
            }
            if tier_index.is_none() {
                self.status = "This tower or upgrade is no longer in the editor catalog.".into();
                return false;
            }
        }
        let id = if kind == Kind::Tower { tower } else { name.to_owned() };
        let previous = self.sel.take();
        self.open_entity(&Tile { kind, id, name: String::new(), icon: None, section: String::new(), modded: true });
        if let Some(Sel::Tower { tier, .. }) = &mut self.sel {
            *tier = tier_index.unwrap_or(0);
        }
        if self.sel.is_none() {
            self.sel = previous;
            self.status = "This item is no longer in the editor catalog.".into();
            return false;
        }
        self.status.clear();
        true
    }

    fn open_change(&mut self, index: usize) {
        let Some(change) = self.draft.changes.get(index).cloned() else { return };
        if !self.open_edited_entity(change.target.kind, &change.target.base, &change.target.name) {
            return;
        }
        // A change on a sub-tower's node: open that sub-tower nested.
        if let Some(Sel::Tower { family, tier }) = &self.sel {
            let t = &family.tiers[*tier];
            if !t.fields.iter().any(|f| f.k == change.key) {
                if let Some(path) = pkg::find_nested(&t.sub_towers, &|s| s.fields.iter().any(|f| f.k == change.key)) {
                    self.enter_nested_path(&path);
                }
            }
        }
        let Some((target, fields)) = self.entity_fields() else { return };
        let Some(field) = fields.into_iter().find(|f| {
            f.k == change.key && self.target_for(&target, f).name == change.target.name
        }) else {
            self.status = "This parameter is no longer in the editor catalog.".into();
            return;
        };
        if let Some(Sel::Tower { family, tier }) = &self.sel {
            let weapons = family.tiers[*tier].weapons.len();
            let group_index = |prefix| field.g.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
            self.tab = group_index('w').or_else(|| group_index('a').map(|i| weapons + i)).unwrap_or(0);
        }
        self.side = false;
        self.open_param(&field);
    }

    fn open_seed(&mut self, index: usize) {
        let Some(seed) = self.draft.seeds.get(index).cloned() else { return };
        if !self.open_edited_entity(seed.target.kind, &seed.target.base, &seed.target.name) {
            return;
        }
        if let Some(Sel::Tower { family, tier }) = &self.sel {
            let t = &family.tiers[*tier];
            let has = |w: &pkg::Weapon| w.projectile.as_ref() == Some(&seed.segs) || w.seg == seed.segs;
            if !t.weapons.iter().any(has) {
                if let Some(path) = pkg::find_nested(&t.sub_towers, &|s| s.weapons.iter().any(has)) {
                    self.enter_nested_path(&path);
                }
            }
        }
        if let Some(Sel::Tower { family, tier }) = &self.sel {
            let weapons = &family.tiers[*tier].weapons;
            if let Some(tab) = weapons.iter().position(|w| w.projectile.as_ref() == Some(&seed.segs) || w.seg == seed.segs) {
                self.tab = tab;
            }
        }
        self.side = false;
        self.rebuild = true;
    }

    fn set_tier(&mut self, tiers: [i64; 3], paragon: bool) {
        if let Some(Sel::Tower { family, tier }) = &mut self.sel {
            if let Some(i) = family.tiers.iter().position(|t| t.paragon == paragon && (paragon || t.tiers3() == tiers)) {
                *tier = i;
                self.tab = 0;
                self.param = None;
                self.rebuild = true;
            }
        }
    }
    fn reaches(&self, target: &Target, f: Option<&Field>) -> Vec<Reach> {
        let upgrade = f.is_some_and(|f| f.g == "Upgrade");
        // A nested sub-tower's fields reach one tier of the host (its nodes differ per tier, so no
        // cascade down the family). HYPOTHESIS: the game's own reach choices there are not read.
        if !self.nest.is_empty() {
            return vec![Reach::Direct, Reach::Isolate];
        }
        match target.kind {
            Kind::Tower | Kind::Bloon if !upgrade => Reach::ALL.to_vec(),
            _ => vec![Reach::Direct, Reach::Isolate],
        }
    }
    fn open_param(&mut self, f: &Field) {
        let Some((target, _)) = self.entity_fields() else { return };
        if let Some(why) = &f.x {
            self.status = format!("Can't change {}: {why}", self.label(&f.l));
            return;
        }
        let t = self.target_for(&target, f);
        let reaches = self.reaches(&t, Some(f));
        let (op, reach, text) = match self.draft.change_for(&t.name, &f.k) {
            Some(c) => (c.op, c.reach, match &c.value { Amount::Num(v) => Self::value_text(f, *v), Amount::Bool(b) => b.to_string() }),
            None => (Op::Set, if reaches.contains(&self.reach) { self.reach } else { reaches[0] },
                     if f.is_bool() { (f.v.as_bool() == Some(true)).to_string() } else { Self::value_text(f, f.number()) }),
        };
        self.param = Some(ParamEdit { field: f.clone(), target: t, op, reach, text });
        self.focus = if f.is_bool() { None } else { Some(Focus::Value) };
        self.status.clear();
    }
    /// Writes the open value editor's change into the draft (or takes it back when it changes nothing).
    fn commit_param(&mut self) {
        let Some(p) = self.param.clone() else { return };
        let f = &p.field;
        let value = if f.is_bool() {
            Amount::Bool(p.text == "true")
        } else {
            match p.text.trim().parse::<f64>() {
                Ok(v) if v.is_finite() => Amount::Num(v),
                _ => {
                    self.status = "Type a number.".into();
                    return;
                }
            }
        };
        let neutral = match (&value, p.op) {
            (Amount::Bool(b), _) => Some(*b) == f.v.as_bool(),
            (Amount::Num(v), Op::Set) => (*v as f32) == (f.number() as f32),
            (Amount::Num(v), Op::Add) => *v == 0.0,
            (Amount::Num(v), Op::Mul) => *v == 1.0,
        };
        let old = self.draft.change_for(&p.target.name, &f.k).cloned();
        if neutral {
            self.draft.remove_change(&p.target.name, &f.k);
        } else {
            self.draft.set_change(Change {
                id: old.as_ref().map(|c| c.id.clone()).unwrap_or_else(pkg::new_id),
                target: p.target.clone(), key: f.k.clone(), field: f.p.clone(), node: f.n.clone(), segs: f.s.clone(), op: p.op, value, reach: p.reach,
            });
        }
        self.reach = p.reach;
        self.confirm_leave = false;
        self.dirty = true;
        self.rebuild = true;
    }
    /// One switch of a flags field (BloonViewModel's immunity toggles): Set the field's whole new
    /// value, as the game's flag binding writes it (one change per field, so the switches combine).
    fn toggle_bit(&mut self, f: &Field, bit: i64) {
        let Some((target, _)) = self.entity_fields() else { return };
        if let Some(why) = &f.x {
            self.status = format!("Can't change {}: {why}", self.label(&f.l));
            return;
        }
        let t = self.target_for(&target, f);
        let cur = match self.draft.change_for(&t.name, &f.k).map(|c| c.value.clone()) { Some(Amount::Num(n)) => n as i64, _ => f.v.as_i64().unwrap_or(0) };
        let reaches = self.reaches(&t, Some(f));
        let reach = self.draft.change_for(&t.name, &f.k).map(|c| c.reach).unwrap_or(if reaches.contains(&self.reach) { self.reach } else { reaches[0] });
        self.param = Some(ParamEdit { field: f.clone(), target: t, op: Op::Set, reach, text: (cur ^ bit).to_string() });
        self.commit_param();
        self.param = None;
    }
    fn toggle_bool(&mut self, f: &Field) {
        let Some((target, _)) = self.entity_fields() else { return };
        if let Some(why) = &f.x {
            self.status = format!("Can't change {}: {why}", self.label(&f.l));
            return;
        }
        let t = self.target_for(&target, f);
        let cur = match self.draft.change_for(&t.name, &f.k).map(|c| c.value.clone()) { Some(Amount::Bool(b)) => b, _ => f.v.as_bool() == Some(true) };
        let reaches = self.reaches(&t, Some(f));
        let reach = self.draft.change_for(&t.name, &f.k).map(|c| c.reach).unwrap_or(if reaches.contains(&self.reach) { self.reach } else { reaches[0] });
        self.param = Some(ParamEdit { field: f.clone(), target: t, op: Op::Set, reach, text: (!cur).to_string() });
        self.commit_param();
        self.param = None;
    }
    fn toggle_seed(&mut self, seed: &str, segs: Vec<(String, String)>, present: bool) {
        let Some((target, _)) = self.entity_fields() else { return };
        if segs.is_empty() {
            self.status = "This weapon has no projectile to add that to.".into();
            return;
        }
        let reach = if self.reach == Reach::Isolate { Reach::CascadeAll } else { self.reach };
        let reach = if target.kind == Kind::Tower && self.nest.is_empty() { reach } else { Reach::Direct };
        self.draft.toggle_seed(&target, &segs, Self::slot_member(seed), seed, present, reach);
        self.confirm_leave = false;
        self.dirty = true;
        self.rebuild = true;
    }
    fn save(&mut self) {
        if self.draft.name.trim().is_empty() {
            self.draft.name = self.text("NewMod", "New Mod");
        }
        let old_version = self.draft.version;
        if self.dirty && self.saved.is_some() {
            self.draft.version = old_version.max(1).saturating_add(1);
        }
        match self.draft.save(&self.root) {
            Ok(path) => {
                self.saved = Some(path);
                self.dirty = false;
                self.confirm_leave = false;
                self.status = "Saved. Checking what it changes...".into();
                self.imports_at_save = Some(crate::official_mods::finished());
                crate::official_mods::refresh_in_background(&self.root);
            }
            Err(e) => {
                self.draft.version = old_version;
                self.status = format!("Couldn't save: {e}");
            }
        }
        self.rebuild = true;
    }
    fn delete(&mut self) -> Option<Closed> {
        let mut removed = Vec::new();
        if let Some(path) = self.saved.take() {
            if let Err(e) = std::fs::remove_file(&path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    self.saved = Some(path);
                    self.status = format!("Couldn't delete this mod: {e}");
                    return None;
                }
            }
            if let Some(file_name) = path.file_name() {
                let is_this = |s: &str| {
                    let p = Path::new(s);
                    p.file_name() == Some(file_name) && pkg::is_created_source(p)
                };
                let mods = crate::modding::directory(&self.root);
                for e in std::fs::read_dir(&mods).into_iter().flatten().flatten() {
                    let ok = std::fs::read(e.path().join(".btd6_official.json"))
                        .ok()
                        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                        .is_some_and(|m| is_this(m["source"].as_str().unwrap_or_default()));
                    if ok && std::fs::remove_dir_all(e.path()).is_ok() {
                        removed.push(e.file_name().to_string_lossy().into_owned());
                    }
                }
                let report = mods.join(".btd6_official_import.json");
                if let Some(mut v) = std::fs::read(&report).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
                    for key in ["skipped", "imported"] {
                        if let Some(a) = v[key].as_array_mut() {
                            a.retain(|s| !is_this(s["source"].as_str().unwrap_or_default()));
                        }
                    }
                    let _ = std::fs::write(&report, serde_json::to_vec_pretty(&v).unwrap_or_default());
                }
            }
            crate::official_mods::refresh_in_background(&self.root);
        }
        Some(Closed::Deleted(removed))
    }

    // ---- input ------------------------------------------------------------------------------------
    fn typing(&mut self) {
        let Some(focus) = self.focus else { return };
        let ctrl = crate::text_input::command_down();
        let mut typed = String::new();
        while let Some(c) = get_char_pressed() {
            if !ctrl && !c.is_control() {
                typed.push(c);
            }
        }
        if ctrl && is_key_pressed(KeyCode::V) {
            typed.push_str(&macroquad::miniquad::window::clipboard_get().unwrap_or_default());
        }
        let erase = crate::text_input::backspace_repeat();
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        let (text, limit, numeric): (&mut String, usize, bool) = match focus {
            Focus::Name => (&mut self.draft.name, 40, false),
            Focus::Description => (&mut self.draft.description, 500, false),
            Focus::Search => (&mut self.search, 30, false),
            Focus::Value => match self.param.as_mut() { Some(p) => (&mut p.text, 16, true), None => return },
            // (SetNamePopup's InputField: m_CharacterLimit 20.)
            Focus::Rename => match self.rename.as_mut() { Some(r) => (&mut r.0, 20, false), None => return },
        };
        let before = text.clone();
        for c in typed.chars() {
            if c.is_control() {
                continue;
            }
            if numeric && !(c.is_ascii_digit() || c == '.' || c == '-') {
                continue;
            }
            if text.chars().count() < limit {
                text.push(c);
            }
        }
        if erase {
            text.pop();
        }
        let changed = *text != before;
        if changed && matches!(focus, Focus::Name | Focus::Description) {
            self.confirm_leave = false;
            self.dirty = true;
        }
        if changed && focus == Focus::Search {
            self.filter_changed();
        }
        if enter && focus == Focus::Rename {
            // Enter also confirms (DEVIATIONS.md: as the Named Monkey popup).
            self.finish_rename(true);
            return;
        }
        if enter {
            if focus == Focus::Value {
                self.commit_param();
                self.param = None;
            }
            self.focus = None;
        }
    }
    fn filter_changed(&mut self) {
        self.tiles = self.make_tiles();
        self.scroll[0] = 0.0;
        self.rebuild = true;
    }

    /// Scrolls `content` inside `viewport` with the wheel (offset in canvas units, kept in range).
    fn scroll_area(n: &mut Node, viewport: &str, content: &str, offset: &mut f32, k: f32, wheel_enabled: bool) {
        let (Some(v), Some(c)) = (n.find(viewport).map(|x| x.screen), n.find(content).map(|x| x.unclipped_screen)) else { return };
        let (mx, my) = mouse_position();
        let wheel = if wheel_enabled { crate::hud::wheel_notches() } else { 0.0 };
        if wheel != 0.0 && v.contains(vec2(mx, my)) {
            *offset -= wheel * 250.0;
        }
        let max = if k > 0.0 { ((c.h - v.h) / k).max(0.0) } else { 0.0 };
        *offset = offset.clamp(0.0, max);
        if let Some(c) = n.find_mut(content) {
            c.rt.pos.y = *offset;
        }
    }

    /// Draws the open editor over everything; Some when it closes.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> Option<Closed> {
        if !self.open {
            return None;
        }
        if self.round_job.as_ref().is_some_and(|j| j.is_finished()) {
            let sets = self.round_job.take().and_then(|j| j.join().ok()).unwrap_or_default();
            self.status = if sets.is_empty() { "No round sets found (run setup).".into() } else { String::new() };
            self.round_sets = Some(sets);
            self.tiles = self.make_tiles();
            self.rebuild = true;
        }
        if let Some(job) = &self.catalog_job {
            let s = job.load(std::sync::atomic::Ordering::SeqCst);
            if s != 0 || self.catalog.is_none() {
                if self.catalog.is_none() || s == 1 {
                    self.catalog = Catalog::load(&pkg::catalog_dir(&self.root));
                    if self.catalog.is_some() {
                        self.tiles = self.make_tiles();
                        self.rebuild = true;
                    }
                }
                if s == 2 && self.catalog.is_none() {
                    self.status = "The editor needs BTD6 58.0 data (run setup) and Python.".into();
                }
                if s != 0 {
                    self.catalog_job = None;
                }
            }
        }
        if let Some(at) = self.imports_at_save {
            if crate::official_mods::finished() > at && !crate::official_mods::running() {
                self.imports_at_save = None;
                self.summary = self.saved.as_ref().and_then(|p| pkg::summary(&crate::modding::directory(&self.root), p));
                self.status = match &self.summary {
                    Some(s) if s.imported => format!("Saved: {} changes to the game's data. It's in your Mods list.", s.changes.len()),
                    Some(s) => format!("Saved, but it can't apply yet: {}", s.why.first().cloned().unwrap_or_default()),
                    None => "Saved.".into(),
                };
                self.rebuild = true;
            }
        }
        self.autotest_step();
        self.typing();
        if !self.icons_registered {
            self.icons_registered = true;
            for stem in self.upgrade_icons.values() {
                if !ctx.sprites.has(stem) {
                    ctx.sprites.register_file(stem, &self.root.join(format!("ui/upgrades/{stem}.png")), MOD_ICON);
                }
            }
        }
        if self.view != View::Manifest {
            // The game browser remains live behind the editor. Cover the gutters and header.
            draw_rectangle(0., 0., screen_width(), screen_height(), Color::from_rgba(10, 58, 109, 255));
        }
        if self.rebuild && self.view == View::Entity {
            self.portrait = None;
            if let Some(Sel::Tower {family, tier}) = &self.sel {
                let t = &family.tiers[*tier];
                let hero = self.is_hero(family);
                if let Some(path) = find_tower_portrait(&self.root, &family.id, t, hero) {
                    let stem = path.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default();
                    let sprite = format!("mod-editor/portrait/{}-{stem}", family.id);
                    if !ctx.sprites.has(&sprite) { ctx.sprites.register_file(&sprite, &path, MOD_ICON); }
                    self.portrait = Some(sprite);
                }
            }
        }
        self.bind();
        let Some(mut node) = self.node.take() else { return None };
        let k = ctx.scale;
        let overlay = self.side || self.param.is_some();
        match self.view {
            View::Browse => Self::scroll_area(&mut node, &format!("{GSCROLL}/Viewport"), GLIST, &mut self.scroll[0], k, !overlay),
            View::Entity if self.round_sel.is_some() => {
                Self::scroll_area(&mut node, &format!("{RV}/Body/Rail/Layout/RoundsScroll/Viewport"), &format!("{RV}/Body/Rail/Layout/RoundsScroll/Viewport/Content"), &mut self.scroll[1], k, !overlay);
                Self::scroll_area(&mut node, &format!("{RV}/Body/Detail/Layout/Timeline/LanesScroll/Viewport"), &format!("{RV}/Body/Detail/Layout/Timeline/LanesScroll/Viewport/Lanes"), &mut self.scroll[2], k, !overlay);
            }
            View::Entity => {
                Self::scroll_area(&mut node, &format!("{TV}/ScrollRect/Mask"), EDITS, &mut self.scroll[1], k, !overlay);
                Self::scroll_area(&mut node, &format!("{TV}/ModDisplay/Mask"), LEFT, &mut self.scroll[2], k, !overlay);
            }
            View::Manifest => {}
        }
        if self.side {
            Self::scroll_area(&mut node, &format!("{SIDE}/ScrollRect/Viewport"), SIDE_LIST, &mut self.scroll[3], k, self.param.is_none());
        }
        crate::uitree::block_input(false);
        draw_tree(&mut node, full, ctx);
        if let Some(closed) = self.draw_rename(full, ctx) {
            self.node = Some(node);
            return closed;
        }
        if self.view == View::Browse {
            if let Some(w) = node.find(GLIST).map(|c| c.unclipped_screen.w / k.max(1e-3)).filter(|w| *w > 100.0) {
                let cols = (((w - 20.0 + 33.0) / 433.0).floor() as usize).max(1);
                if cols != self.grid_cols {
                    self.grid_cols = cols;
                    self.rebuild = true;
                }
            }
        }
        let closed = if is_mouse_button_pressed(MouseButton::Left) { self.click(&mut node) } else { None };
        let closed = closed.or_else(|| if is_key_pressed(KeyCode::Escape) { self.escape() } else { None });
        self.node = Some(node);
        if closed.is_some() {
            self.open = false;
        }
        crate::uitree::block_input(self.open);
        closed
    }

    /// The frame's EditNameBtn: EntityViewModel.HandleEditNameClicked (VERIFIED-DECOMP @0x18074f760)
    /// opens PopupScreen.ShowSetNamePopup with GetText("Name") / GetText("SetName"), the mod's name
    /// as the default and, on OK, the rename (OnChangeNameClicked b__0 -> RenameActive; RenameTo
    /// @0x18076f090 ignores a blank name).
    fn open_rename(&mut self) {
        if self.name_popup.is_none() {
            self.name_popup = Node::load(&self.root.join("ui/prefabs/SetNamePopup.json"));
        }
        self.start_rename(get_time());
    }
    fn start_rename(&mut self, now: f64) {
        let name: String = self.draft.name.chars().take(20).collect();
        self.rename = Some((name, now));
        self.focus = Some(Focus::Rename);
    }
    fn finish_rename(&mut self, ok: bool) {
        if let Some((name, _)) = self.rename.take() {
            if ok && !name.trim().is_empty() && name != self.draft.name {
                self.draft.name = name;
                self.confirm_leave = false;
                self.dirty = true;
                self.rebuild = true;
            }
        }
        self.focus = None;
    }
    /// The open SetNamePopup over the editor (modal). Some(result) when this frame's input was its.
    fn draw_rename(&mut self, full: R, ctx: &mut Ctx) -> Option<Option<Closed>> {
        const P: &str = "AnimatedObject";
        let (text, opened) = self.rename.clone()?;
        let k = ((get_time() - opened) / 0.25).clamp(0.0, 1.0) as f32;
        let (title, body, ok, cancel) = (self.text("Name", "Name"), self.text("SetName", "Set Name"), self.text("OK", "OK"), self.text("Cancel", "Cancel"));
        let caret = if self.focus == Some(Focus::Rename) && (get_time() * 2.0) as i64 % 2 == 0 { "|" } else { "" };
        let n = self.name_popup.as_mut()?;
        n.set_text(&format!("{P}/Banner/Title"), &title);
        n.set_text(&format!("{P}/Description"), &body);
        n.set_text(&format!("{P}/Confirm/Text"), &ok);
        n.set_text(&format!("{P}/Cancel/Text"), &cancel);
        n.set_text(&format!("{P}/InputField/Text Area/Text"), &format!("{text}{caret}"));
        // Popup.TransitionAnim.Scale (as the Named Monkey popup).
        let back = 1.70158;
        let e = 1.0 + (back + 1.0) * (k - 1.0).powi(3) + back * (k - 1.0).powi(2);
        if let Some(a) = n.find_mut(P) {
            a.rt.scale = vec2(e, e);
        }
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        draw_tree(n, full, ctx);
        if k >= 1.0 && is_mouse_button_pressed(MouseButton::Left) {
            let at = vec2(mouse_position().0, mouse_position().1);
            let hit = |p: &str| n.rect(&format!("{P}/{p}")).is_some_and(|r| r.contains(at));
            if hit("Confirm") {
                self.finish_rename(true);
            } else if hit("Cancel") {
                self.finish_rename(false);
            } else if hit("InputField") {
                self.focus = Some(Focus::Rename);
            }
        } else if is_key_pressed(KeyCode::Escape) {
            self.finish_rename(false);
        }
        crate::uitree::block_input(true);
        Some(None)
    }

    fn escape(&mut self) -> Option<Closed> {
        if self.focus.is_some() {
            self.focus = None;
        } else if self.links {
            self.links = false;
        } else if self.param.is_some() {
            self.param = None;
        } else if self.side {
            self.side = false;
        } else if self.view == View::Entity {
            self.view = View::Browse;
            self.rebuild = true;
        } else if self.view == View::Browse {
            self.view = View::Manifest;
            self.rebuild = true;
        } else {
            return self.leave();
        }
        None
    }

    /// Closes the editor, unless there are unsaved changes and this is the first try.
    fn leave(&mut self) -> Option<Closed> {
        if self.dirty && !self.confirm_leave {
            self.confirm_leave = true;
            self.status = "This mod has unsaved changes: Save keeps them; leave again to drop them.".into();
            return None;
        }
        Some(Closed::Done)
    }

    fn click(&mut self, n: &mut Node) -> Option<Closed> {
        let (mx, my) = mouse_position();
        self.click_at(n, vec2(mx, my))
    }

    fn click_at(&mut self, n: &mut Node, at: Vec2) -> Option<Closed> {
        let hit = |p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        let was_focus = self.focus.take();
        // (A click elsewhere commits what was being typed.)
        if was_focus == Some(Focus::Value) && !hit(&format!("{PV}/Bottom/EditableValueGroup/ParameterAmount")) {
            self.commit_param();
        }
        if self.view == View::Manifest {
            for (index,(kind,base,name)) in self.draft.edited().into_iter().enumerate() {
                if hit(&format!("{MP}/Content/ModContent/ModContentPreview/ContentLayout/I{index}")) {
                    self.open_edited_entity(kind, &base, &name);
                    return None;
                }
            }
            if hit(&format!("{MP}/Background/TopInfo/ModNameInput")) || hit(&format!("{MP}/Background/TopInfo/EditModNameIcon")) {
                self.focus = Some(Focus::Name);
            } else if hit(&format!("{MP}/Content/DescriptionColumn/ModDescription")) {
                self.focus = if was_focus == Some(Focus::Description) && hit(&format!("{MP}/Content/DescriptionColumn/ModDescription/DoneDescriptionIcon")) { None } else { Some(Focus::Description) };
            } else if hit(&format!("{MP}/Content/ButtonGroup/EditBtn")) || hit(&format!("{MP}/Content/ModContent")) {
                self.view = View::Browse;
                self.tiles = self.make_tiles();
                self.rebuild = true;
            } else if hit(&format!("{MP}/Content/ButtonGroup/PreviewContentBtn")) {
                self.save();
            } else if hit(&format!("{MP}/Content/SecondaryActionsLeft/DeleteBtn")) {
                if self.confirm_delete || self.saved.is_none() {
                    self.confirm_delete = false;
                    return self.delete();
                }
                self.confirm_delete = true;
                self.status = "Click Delete again to delete this mod.".into();
            } else if hit("ModPackageView/CloseBtn") {
                return self.leave();
            }
            if !hit(&format!("{MP}/Content/SecondaryActionsLeft/DeleteBtn")) {
                self.confirm_delete = false;
            }
            return None;
        }
        // The frame.
        if hit(&format!("{TOP}/HomeButton")) {
            self.param = None;
            self.view = View::Manifest;
            self.rebuild = true;
            return None;
        }
        if hit(&format!("{TOP}/TitleBanner/EditNameBtn")) {
            self.param = None;
            self.open_rename();
            return None;
        }
        if hit(&format!("{TOP}/ModListBtn")) {
            self.side = !self.side;
            if self.side {
                self.param = None;
            }
            self.rebuild = true;
            return None;
        }
        if hit(&format!("{TOP}/SaveButton")) {
            self.save();
            return None;
        }
        if hit(&format!("{TOP}/ResetButton")) {
            let before = (self.draft.changes.len(), self.draft.seeds.len());
            match self.entity_fields() {
                Some((t, _)) if self.view == View::Entity => {
                    self.draft.reset_entity(&t.name);
                    if let Some(Sel::Tower { family, tier }) = &self.sel {
                        if let Some(u) = family.tiers[*tier].upgrade.clone() {
                            self.draft.reset_entity(&u);
                        }
                    }
                    self.status = "This entity's changes were taken back.".into();
                }
                _ => self.status = "Open something to reset its changes.".into(),
            }
            self.param = None;
            if before != (self.draft.changes.len(), self.draft.seeds.len()) {
                self.confirm_leave = false;
                self.dirty = true;
            }
            self.rebuild = true;
            return None;
        }
        if self.links && self.param.is_some() {
            self.links_click(n, at);
            return None;
        }
        self.links = false;
        // Parameter editor renders above SidePanelRoot: clicks inside edit/cycle; outside dismisses.
        if self.param.is_some() {
            if self.param_click(n, at, was_focus) {
                return None;
            }
            // Outside the value editor: it closes (what was typed is kept).
            if !hit(PARAM) {
                if was_focus != Some(Focus::Value) {
                    self.commit_param();
                }
                self.param = None;
                self.rebuild = true;
            }
            return None;
        }
        if self.side {
            if hit(&format!("{SIDE}/TopGroup/CloseBtn")) {
                self.side = false;
                return None;
            }
            if hit(SIDE) {
                let in_list = hit(&format!("{SIDE}/ScrollRect/Viewport"));
                if in_list {
                    for i in 0..self.draft.changes.len() {
                        if hit(&format!("{SIDE_LIST}/R{}", i + 1)) {
                            self.open_change(i);
                            return None;
                        }
                    }
                    let seed_start = 1 + self.draft.changes.len();
                    for j in 0..self.draft.seeds.len() {
                        if hit(&format!("{SIDE_LIST}/R{}", seed_start + j)) {
                            self.open_seed(j);
                            return None;
                        }
                    }
                }
                return None;
            }
            // Outside the side panel (on OverlayDismissBackdrop): dismiss instead of clicking through.
            self.side = false;
            return None;
        }
        if self.view == View::Entity && hit(&format!("{CRUMBS}/BackButton")) {
            if self.leave_nested() {
                return None;
            }
            self.view = View::Browse;
            self.tiles = self.make_tiles();
            self.rebuild = true;
            return None;
        }
        match self.view {
            View::Browse => self.browse_click(n, at),
            View::Entity if self.round_sel.is_some() => self.round_click(n, at),
            View::Entity => self.entity_click(n, at),
            View::Manifest => {}
        }
        None
    }

    fn param_click(&mut self, n: &Node, at: Vec2, was_focus: Option<Focus>) -> bool {
        let hit = |p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        let Some(mut p) = self.param.clone() else { return false };
        let reaches = self.reaches(&p.target, Some(&p.field));
        let next_reach = |r: Reach| reaches[(reaches.iter().position(|x| *x == r).unwrap_or(0) + 1) % reaches.len()];
        if p.field.is_bool() {
            if hit(&format!("{PT}/Bottom/Toggle")) {
                p.text = if p.text == "true" { "false".into() } else { "true".into() };
            } else if hit(&format!("{PT}/ParameterInfo/LinkTypeGroup")) {
                p.reach = next_reach(p.reach);
            } else if hit(&format!("{PT}/Bottom/OriginalStateGroup/ResetBtn")) {
                self.draft.remove_change(&p.target.name, &p.field.k);
                self.param = None;
                self.confirm_leave = false;
                self.dirty = true;
                self.rebuild = true;
                return true;
            } else {
                return hit(PARAM);
            }
            self.param = Some(p);
            self.commit_param();
            return true;
        }
        if hit(&format!("{PV}/Bottom/EditableValueGroup/ParameterAmount")) {
            if was_focus != Some(Focus::Value) {
                p.text.clear();
            }
            self.param = Some(p);
            self.focus = Some(Focus::Value);
            return true;
        }
        if hit(&format!("{PV}/ParameterInfo/ParameterHeader/FieldLink/LinkBtn")) {
            self.param = Some(p);
            self.commit_param();
            self.links = true;
            return true;
        }
        if hit(&format!("{PV}/ParameterInfo/LinkTypeGroup/LinkTypeBtn")) {
            p.reach = next_reach(p.reach);
        } else if hit(&format!("{PV}/ParameterInfo/LinkTypeGroup/ModOPBtn")) {
            // Set <-> Add only: the game's Link Type Editor keeps its Mul toggle unavailable
            // (VERIFIED-DECOMP LinkEditorPanelView.ShowAvailability @0x18072cc70:
            // SetAvailable(mulToggle, false)); a loaded package's Mul change stays as it is.
            p.op = if p.op == Op::Set { Op::Add } else { Op::Set };
            // (Add starts from nothing, Multiply from one; Set from the value.)
            p.text = match p.op { Op::Set => Self::value_text(&p.field, p.field.number()), Op::Add => "0".into(), Op::Mul => "1".into() };
        } else if hit(&format!("{PV}/Bottom/OriginalValueGroup/ResetBtn")) {
            self.draft.remove_change(&p.target.name, &p.field.k);
            self.param = None;
            self.confirm_leave = false;
            self.dirty = true;
            self.rebuild = true;
            return true;
        } else {
            return hit(PARAM);
        }
        self.param = Some(p);
        self.commit_param();
        true
    }

    fn browse_click(&mut self, n: &Node, at: Vec2) {
        let hit = |p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        for (node, _, rail) in RAILS {
            if hit(&format!("{RAIL}/{node}")) {
                self.rail = rail;
                if rail == Rail::Rounds && self.round_sets.is_none() && self.round_job.is_none() {
                    let root = self.root.clone();
                    self.round_job = Some(std::thread::spawn(move || load_round_sets(&root)));
                    self.status = "Reading the round sets...".into();
                }
                self.filter = 0;
                self.filter_changed();
                return;
            }
        }
        if hit(&format!("{GSCROLL}/Header/SearchPanel/SearchBar")) {
            self.focus = Some(Focus::Search);
            self.rebuild = true;
            return;
        }
        if let Some(i) = (0..self.filters().len()).find(|i| hit(&format!("{GSCROLL}/ContentFilters/F{i}"))) {
            self.filter = i;
            self.filter_changed();
            return;
        }
        let in_viewport = n.rect(&format!("{GSCROLL}/Viewport")).filter(|r| r.w > 0.0 && r.h > 0.0).is_none_or(|r| r.contains(at));
        if in_viewport {
            let sections = n.find(GLIST).map(|c| c.children.len()).unwrap_or(0);
            for s in 0..sections {
                if let Some(i) = (0..self.tiles.len()).find(|i| hit(&format!("{GLIST}/S{s}/ComponentGrid/T{i}"))) {
                    let tile = self.tiles[i].clone();
                    if self.rail == Rail::Rounds {
                        if let Some(at) = self.round_sets.iter().flatten().position(|(id, _)| *id == tile.id) {
                            self.round_sel = Some((at, 0));
                            self.sel = None;
                            self.nest.clear();
                            self.view = View::Entity;
                            self.scroll[1] = 0.0;
                            self.param = None;
                            self.rebuild = true;
                        }
                        return;
                    }
                    self.round_sel = None;
                    self.open_entity(&tile);
                    return;
                }
            }
        }
    }

    fn entity_click(&mut self, n: &Node, at: Vec2) {
        let hit = |p: &str| n.rect(p).is_some_and(|r| r.contains(at));
        let in_mask = |p: &str| n.rect(p).filter(|r| r.w > 0.0 && r.h > 0.0).is_none_or(|r| r.contains(at));
        let Some((target, fields)) = self.entity_fields() else { return };
        let in_left = in_mask(&format!("{TV}/ModDisplay/Mask"));
        // A bloon's variant chips open that variant (BindVariantItem's click: NavigateTo).
        if let Some(Sel::Simple { kind: Kind::Bloon, entity }) = self.sel.clone() {
            if self.bloon_selected() {
                let variants = self.bloon_variants(&entity);
                if let Some(v) = (0..variants.len()).find(|i| hit(&format!("{BLEFT}/Toggles/V{i}"))).map(|i| &variants[i]) {
                    if v.id != entity.id {
                        let tile = Tile { kind: Kind::Bloon, id: v.id.clone(), name: String::new(), icon: None, section: String::new(), modded: false };
                        self.open_entity(&tile);
                    }
                    return;
                }
            }
        }
        if in_left && hit(&format!("{LEFT}/GameAssetDisplay/PortraitContainer/InsertImage/SwitchVisualButton")) {
            self.show_icon = !self.show_icon;
            self.rebuild = true;
            return;
        }
        // Tiers.
        if in_left { if let Some(Sel::Tower { family, tier }) = self.sel.clone() {
            if hit(&format!("{LEFT}/TowerUpgradeButtons/BaseTowerButton")) {
                return self.set_tier([0; 3], false);
            }
            if hit(&format!("{LEFT}/TowerUpgradeButtons/ParagonButton")) {
                return self.set_tier([0; 3], true);
            }
            let cur = family.tiers[tier].tiers3();
            for (p, row) in ["TopPath", "MiddlePath", "BottomPath"].iter().enumerate() {
                for k in 1..=5i64 {
                    if hit(&format!("{LEFT}/PathSelection/{row}/U{k}")) {
                        // The same crosspath when the game has it, else this path alone.
                        let mut want = cur;
                        want[p] = if cur[p] == k { k - 1 } else { k };
                        let exists = |t: [i64; 3]| family.tiers.iter().any(|x| !x.paragon && x.tiers3() == t);
                        if !exists(want) {
                            want = [0; 3];
                            want[p] = k;
                        }
                        return self.set_tier(want, false);
                    }
                }
            }
            if let Some(i) = (0..family.tiers.len()).find(|i| hit(&format!("{LEFT}/HeroLevels/L{i}"))) {
                if let Some(Sel::Tower { tier, .. }) = &mut self.sel {
                    *tier = i;
                }
                self.tab = 0;
                self.rebuild = true;
                return;
            }
        } }
        if !in_mask(&format!("{TV}/ScrollRect/Mask")) {
            return;
        }
        let stats: Vec<Field> = fields.iter().filter(|f| (f.g == "Stats" || f.g == "Upgrade") && !f.is_bool()).cloned().collect();
        for (i, f) in stats.iter().enumerate() {
            if hit(&format!("{EDITS}/Stats/P{i}")) {
                return self.open_param(f);
            }
        }
        if hit(&format!("{EDITS}/StatsHeader/ResetBtn")) {
            for f in &stats {
                let t = self.target_for(&target, f);
                self.draft.remove_change(&t.name, &f.k);
            }
            self.confirm_leave = false;
            self.dirty = true;
            self.rebuild = true;
            return;
        }
        let props: Vec<(Field, Option<(i64, String)>)> = prop_tags(&fields).into_iter().map(|(f, b)| (f.clone(), b)).collect();
        for (i, (f, bit)) in props.iter().enumerate() {
            if hit(&format!("{EDITS}/Properties/G{i}/EditParameterBtn")) {
                return self.open_param(f);
            }
            if hit(&format!("{EDITS}/Properties/G{i}")) {
                return match bit { Some((b, _)) => self.toggle_bit(f, *b), None => self.toggle_bool(f) };
            }
        }
        if hit(&format!("{EDITS}/Properties/SectionHeader/ResetBtn")) {
            for (f, _) in &props {
                self.draft.remove_change(&target.name, &f.k);
            }
            self.confirm_leave = false;
            self.dirty = true;
            self.rebuild = true;
            return;
        }
        let (weapons, abilities) = match &self.sel {
            Some(Sel::Tower { family, tier }) => (family.tiers[*tier].weapons.clone(), family.tiers[*tier].abilities.len()),
            _ => (Vec::new(), 0),
        };
        let sub_tabs = match &self.sel {
            Some(Sel::Tower { family, tier }) => usize::from(!family.tiers[*tier].sub_towers.is_empty() && self.t_secondary.is_some()),
            _ => 0,
        };
        let tabs = weapons.len() + abilities + sub_tabs;
        if let Some(i) = (0..tabs).find(|i| hit(&format!("{EDITS}/Tabs/Tabs/Tab{i}"))
            || hit(&format!("{EDITS}/Tabs/MainSectionContent/Choices/Choice{i}"))) {
            self.tab = i;
            self.rebuild = true;
            return;
        }
        // A sub-tower row (AddSubTowerItem's JumpTo): opens that sub-tower nested.
        if sub_tabs == 1 && self.tab.min(tabs - 1) == tabs - 1 {
            let count = match &self.sel { Some(Sel::Tower { family, tier }) => family.tiers[*tier].sub_towers.len(), _ => 0 };
            if let Some(i) = (0..count).find(|i| hit(&format!("{EDITS}/Tabs/MainSectionContent/SubTowers/Sub{i}"))) {
                if !self.enter_nested(i) {
                    self.status = "This sub-tower can't be opened in the editor.".into();
                }
                return;
            }
        }
        if tabs > 0 {
            let tab = self.tab.min(tabs - 1);
            let group = if tab < weapons.len() { format!("w{tab}") } else { format!("a{}", tab - weapons.len()) };
            for (i, f) in fields.iter().filter(|f| f.g == group && f.is_bool()).enumerate() {
                let path = format!("{EDITS}/Tabs/MainSectionContent/Options/G{i}");
                if hit(&format!("{path}/EditParameterBtn")) { return self.open_param(f); }
                if hit(&path) { return self.toggle_bool(f); }
            }
            let tab_fields: Vec<Field> = fields.iter().filter(|f| f.g == group && !f.is_bool()).cloned().collect();
            for (i, f) in tab_fields.iter().enumerate() {
                if hit(&format!("{EDITS}/Tabs/MainSectionContent/TabParams/P{i}")) {
                    return self.open_param(f);
                }
            }
            if hit(&format!("{EDITS}/Tabs/MainSectionContent/TabHeader/ResetBtn")) {
                for f in fields.iter().filter(|f| f.g == group) {
                    self.draft.remove_change(&target.name, &f.k);
                }
                self.confirm_leave = false;
                self.dirty = true;
                self.rebuild = true;
                return;
            }
            if let Some(w) = weapons.get(tab) {
                if hit(&format!("{EDITS}/Tabs/MainSectionContent/Effects/SectionHeader/ResetBtn")) {
                    let proj = w.projectile.clone().unwrap_or_default();
                    self.draft.seeds.retain(|s| !(s.target.name == target.name && (s.segs == proj || s.segs == w.seg)));
                    self.confirm_leave = false;
                    self.dirty = true;
                    self.rebuild = true;
                    return;
                }
                for (i, (seed, segs, present)) in self.seed_slots(w).into_iter().enumerate() {
                    if hit(&format!("{EDITS}/Tabs/MainSectionContent/Effects/E{i}")) {
                        return self.toggle_seed(&seed, segs, present);
                    }
                }
            }
        }
    }

    /// RRBTD6_MOD_EDITOR (autotest): browse | tower | param | summary | manifest, once the catalog is in.
    fn autotest_step(&mut self) {
        let Some(step) = self.autotest.clone() else { return };
        if self.catalog.is_none() {
            return;
        }
        self.autotest = None;
        if step == "manifest" {
            self.draft.name = "Sharper Darts".into();
            self.draft.description = "Dart Monkeys pierce one more bloon, and their darts seek.".into();
        }
        if step == "manifest" || step == "summary" || step == "param" || step == "tower" {
            if let Some(f) = self.family("DartMonkey") {
                let t = &f.tiers[0];
                let target = Target { kind: Kind::Tower, name: t.name.clone(), base: f.id.clone(), guid: t.guid.clone(), tiers: t.tiers3() };
                if let Some(p) = t.fields.iter().find(|x| x.p == "pierce") {
                    self.draft.set_change(Change { id: pkg::new_id(), target: target.clone(), key: p.k.clone(), field: p.p.clone(), node: p.n.clone(), segs: p.s.clone(), op: Op::Add, value: Amount::Num(1.0), reach: Reach::CascadeAll });
                }
                if let Some(w) = t.weapons.first() {
                    if let Some(proj) = w.projectile.clone() {
                        self.draft.toggle_seed(&target, &proj, "behaviors", "homing", false, Reach::CascadeAll);
                    }
                }
            }
        }
        match step.as_str() {
            "browse" => {
                self.view = View::Browse;
                self.tiles = self.make_tiles();
            }
            "tower" | "param" | "summary" => {
                self.view = View::Browse;
                self.tiles = self.make_tiles();
                if let Some(t) = self.tiles.iter().find(|t| t.id == "DartMonkey").cloned() {
                    self.open_entity(&t);
                }
                if step == "param" {
                    if let Some(Sel::Tower { family, .. }) = &self.sel {
                        if let Some(f) = family.tiers[0].fields.iter().find(|x| x.p == "pierce").cloned() {
                            self.open_param(&f);
                            self.focus = None;
                        }
                    }
                }
                if step == "summary" {
                    if let Ok(path) = std::env::var("RRBTD6_MOD_EDITOR_SOURCE") {
                        self.summary = pkg::summary(&crate::modding::directory(&self.root), Path::new(&path));
                        self.saved = Some(PathBuf::from(path));
                        self.dirty = false;
                    }
                    self.side = true;
                }
            }
            _ => {}
        }
        self.rebuild = true;
    }
}

/// A summary line's before / after: numbers and flags as they are; for a whole object, the
/// members that differ.
fn change_text(before: &serde_json::Value, after: &serde_json::Value) -> String {
    use serde_json::Value;
    if let (Value::Object(a), Value::Object(b)) = (before, after) {
        let mut parts = Vec::new();
        for (k, v) in b {
            match a.get(k) {
                Some(old) if old == v => {}
                Some(old) if !old.is_object() && !old.is_array() && !v.is_object() && !v.is_array() => parts.push(format!("{k} {} -> {}", pkg::show_value(old), pkg::show_value(v))),
                Some(_) => parts.push(format!("{k} changed")),
                None => parts.push(format!("{k} added")),
            }
        }
        for k in a.keys().filter(|k| !b.contains_key(*k)) {
            parts.push(format!("{k} removed"));
        }
        let more = parts.len().saturating_sub(4);
        parts.truncate(4);
        if more > 0 {
            parts.push(format!("+{more} more"));
        }
        return parts.join(", ");
    }
    format!("{} -> {}", pkg::show_value(before), pkg::show_value(after))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn summary_lines_say_what_changed() {
        assert_eq!(change_text(&json!(0.95), &json!(0.475)), "0.95 -> 0.475");
        assert_eq!(change_text(&json!({"pierce": 2.0, "a": [1], "b": 1}), &json!({"pierce": 3.0, "a": [2], "c": true})),
                   "a changed, c added, pierce 2 -> 3, b removed");
    }

    #[test]
    fn saved_upgrade_cost_opens_the_correct_parameter() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let dir = pkg::catalog_dir(&root);
        let Some(catalog) = Catalog::load(&dir) else { return };
        let Some(family) = Family::load(&dir, "DartMonkey") else { return };
        let tier = family.tiers.iter().find(|t| t.tiers3() == [1, 0, 0]).unwrap();
        let name = tier.upgrade.as_ref().unwrap().clone();
        let upgrade = family.upgrades.iter().find(|u| u.name == name).unwrap();
        let field = upgrade.fields.iter().find(|f| f.p == "cost").unwrap();
        let mut editor = ModEditor::load(&root, HashMap::new());
        editor.catalog = Some(catalog);
        editor.draft = Draft::new("Upgrade cost test");
        editor.draft.set_change(Change {
            id: pkg::new_id(),
            target: Target { kind: Kind::Upgrade, name: name.clone(), base: name.clone(),
                guid: upgrade.guid.clone().unwrap_or_default(), tiers: [0; 3] },
            key: field.k.clone(), field: field.p.clone(), node: field.n.clone(),
            segs: field.s.clone(), op: Op::Set, value: Amount::Num(123.0), reach: Reach::Direct,
        });
        editor.side = true;
        editor.open_change(0);
        assert!(matches!(editor.sel, Some(Sel::Tower {ref family, tier}) if family.tiers[tier].tiers3() == [1, 0, 0]));
        let edit = editor.param.unwrap();
        assert_eq!(edit.target.name, name);
        assert_eq!(edit.text, "123");
        assert!(!editor.side);
    }

    /// A sub-tower row opens that sub-tower nested; its edit is a change on the host tier with
    /// segments through the host (official_mods.py sub_towers), survives a package round trip, and
    /// reopens the nested view; the back button leaves it.
    #[test]
    fn sub_tower_opens_nested_and_its_edit_round_trips() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let dir = pkg::catalog_dir(&root);
        let Some(catalog) = Catalog::load(&dir) else { return };
        let Some(family) = Family::load(&dir, "EngineerMonkey") else { return };
        let Some(at) = family.tiers.iter().position(|t| t.sub_towers.iter().any(|s| s.openable() && !s.fields.is_empty())) else { return };
        let host = family.tiers[at].clone();
        let mut editor = ModEditor::load(&root, HashMap::new());
        editor.catalog = Some(catalog);
        editor.draft = Draft::new("Sub-tower test");
        editor.sel = Some(Sel::Tower { family: family.clone(), tier: at });
        let i = host.sub_towers.iter().position(|s| s.openable() && !s.fields.is_empty()).unwrap();
        assert!(editor.enter_nested(i));
        let (target, fields) = editor.entity_fields().unwrap();
        // The entity changes land on stays the host tier.
        assert_eq!((target.name.as_str(), target.guid.as_str()), (host.name.as_str(), host.guid.as_str()));
        let field = fields.iter().find(|f| !f.is_bool() && f.t != "bits" && f.x.is_none() && !f.s.is_empty()).cloned().unwrap();
        assert_eq!(editor.reaches(&target, Some(&field)), vec![Reach::Direct, Reach::Isolate]);
        editor.draft.set_change(Change {
            id: pkg::new_id(), target: target.clone(), key: field.k.clone(), field: field.p.clone(), node: field.n.clone(),
            segs: field.s.clone(), op: Op::Mul, value: Amount::Num(2.0), reach: Reach::Direct,
        });
        let back = Draft::from_package(&editor.draft.package()).expect("the saved package reads back");
        assert_eq!(back.changes.len(), 1);
        assert_eq!((&back.changes[0].key, &back.changes[0].segs, &back.changes[0].target.name), (&field.k, &field.s, &host.name));
        editor.draft = back;
        assert!(editor.leave_nested());
        assert!(editor.sel.as_ref().is_some_and(|s| matches!(s, Sel::Tower { family, tier } if family.tiers[*tier].nested.is_none())));
        editor.open_change(0);
        assert!(matches!(&editor.sel, Some(Sel::Tower { family, tier }) if family.tiers[*tier].nested.is_some()));
        assert_eq!(editor.nest.len(), 1);
        assert!(editor.param.is_some());
        assert!(editor.leave_nested() && editor.nest.is_empty());
    }

    #[test]
    fn buccaneer_weapon_choices_and_ability_tab_keep_their_catalog_indices() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let Some(family) = Family::load(&pkg::catalog_dir(&root), "MonkeyBuccaneer") else { return };
        let tier = family.tiers.iter().position(|t| t.tiers3() == [0, 4, 0]).unwrap();
        let weapons = family.tiers[tier].weapons.len();
        assert!(weapons > 1 && !family.tiers[tier].abilities.is_empty());
        let mut editor = ModEditor::load(&root, HashMap::new());
        editor.sel = Some(Sel::Tower { family, tier });
        editor.view = View::Entity;
        editor.rebuild = true;
        for (path, expected) in [
            ("MainSectionContent/Choices/Choice1".to_owned(), 1),
            (format!("Tabs/Tab{weapons}"), weapons),
            ("Tabs/Tab0".to_owned(), 0),
        ] {
            editor.bind();
            let mut tree = editor.node.take().unwrap();
            let path = format!("{EDITS}/Tabs/{path}");
            tree.find_mut(&path).unwrap().screen = Rect::new(10., 10., 40., 40.);
            assert!(tree.rect(&path).is_some(), "inactive {path}");
            editor.entity_click(&tree, vec2(20., 20.));
            assert_eq!(editor.tab, expected);
            editor.node = Some(tree);
        }
    }

    #[test]
    fn round_view_lists_every_round_and_the_selected_rounds_groups() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let mut editor = ModEditor::load(&root, HashMap::new());
        if editor.round_view.is_none() {
            return;
        }
        let sets = load_round_sets(&root);
        let (_, rounds) = sets.first().cloned().expect("game.json round sets");
        assert!(rounds.len() >= 100);
        editor.round_sets = Some(sets);
        editor.round_sel = Some((0, 0));
        editor.view = View::Entity;
        editor.rebuild = true;
        editor.bind();
        let n = editor.node.as_ref().unwrap();
        assert_eq!(n.find(&format!("{RV}/Body/Rail/Layout/RoundsScroll/Viewport/Content")).unwrap().children.len(), rounds.len());
        assert_eq!(n.find(&format!("{RV}/Body/Detail/Layout/Timeline/LanesScroll/Viewport/Lanes")).unwrap().children.len(), rounds[0].len());
    }

    #[test]
    fn linked_changes_take_a_lower_tiers_cascade_and_ops_read_as_the_game() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let mut editor = ModEditor::load(&root, HashMap::new());
        let Some(fam) = editor.family("DartMonkey") else { return };
        let (low, high) = (fam.tier_named("DartMonkey").unwrap().clone(), fam.tier_named("DartMonkey-200").unwrap().clone());
        let fl = low.fields.iter().find(|f| f.l == "ProjectilePierce").unwrap().clone();
        let fh = high.fields.iter().find(|f| f.l == "ProjectilePierce" && f.g == fl.g).unwrap().clone();
        let t = |name: &str, tiers: [i64; 3]| Target { kind: Kind::Tower, name: name.into(), base: "DartMonkey".into(), guid: String::new(), tiers };
        let ch = |target: Target, f: &Field, reach: Reach, op: Op, v: f64| Change { id: pkg::new_id(), target, key: f.k.clone(), field: f.p.clone(), node: f.n.clone(), segs: Vec::new(), op, value: Amount::Num(v), reach };
        editor.draft.set_change(ch(t("DartMonkey", [0, 0, 0]), &fl, Reach::CascadeAll, Op::Add, 2.0));
        editor.draft.set_change(ch(t("DartMonkey-200", [2, 0, 0]), &fh, Reach::Direct, Op::Set, 5.0));
        assert_eq!(editor.linked(&t("DartMonkey-200", [2, 0, 0]), &fh), vec![0, 1]);
        editor.draft.changes[0].reach = Reach::Direct;
        assert_eq!(editor.linked(&t("DartMonkey-200", [2, 0, 0]), &fh), vec![1]);
        assert_eq!(ModEditor::op_text(&fh, &editor.draft.changes[1]), "= 5");
        editor.draft.changes[0].value = Amount::Num(-1.5);
        assert_eq!(ModEditor::op_text(&fl, &editor.draft.changes[0]), "- 1.5");
        assert_eq!(ModEditor::tier_path(&t("DartMonkey-200", [2, 0, 0])), "2-0-0");
    }

    #[test]
    fn rename_popup_keeps_the_name_on_blank_or_cancel() {
        let mut e = ModEditor::load(Path::new("no-such-extraction"), HashMap::new());
        e.draft.name = "A very long mod name of thirty chars".into();
        e.start_rename(0.0);
        assert_eq!(e.rename.as_ref().unwrap().0.chars().count(), 20);
        e.rename.as_mut().unwrap().0 = "   ".into();
        e.finish_rename(true);
        assert_eq!(e.draft.name, "A very long mod name of thirty chars");
        e.start_rename(0.0);
        e.rename.as_mut().unwrap().0 = "Short".into();
        e.finish_rename(false);
        assert_eq!(e.draft.name, "A very long mod name of thirty chars");
        e.start_rename(0.0);
        e.rename.as_mut().unwrap().0 = "Short".into();
        e.finish_rename(true);
        assert!(e.draft.name == "Short" && e.dirty && e.rename.is_none() && e.focus.is_none());
    }

    #[test]
    fn bloon_browser_shows_one_tile_per_group() {
        let b = |id: &str, browse: Option<(&str, &str, bool, i64)>| serde_json::from_value::<pkg::Entity>(serde_json::json!({
            "id": id, "browse": browse.map(|(s, k, h, l)| serde_json::json!([s, k, h, l]))})).unwrap();
        let list = vec![b("Bloonarius2", Some(("Bosses", "Bloonarius", false, 1))), b("Bloonarius1", Some(("Bosses", "Bloonarius", false, 1))),
            b("Red", Some(("Bloons", "Red", false, 1))), b("RedCamo", None), b("Golden", Some(("Special", "Golden", true, 1))),
            b("DiamondbackDiamondBloon1", Some(("Special", "DiamondBloon", true, 1))), b("DiamondBloon", Some(("Special", "DiamondBloon", true, 1))),
            b("Moab", Some(("MOABs", "Moab", false, 1)))];
        let g = bloon_groups(&list);
        let got: Vec<(&str, &str, usize)> = g.iter().map(|(s, _, m)| (s.as_str(), m[0].id.as_str(), m.len())).collect();
        assert_eq!(got, [("Bloons", "Red", 1), ("MOABs", "Moab", 1), ("Bosses", "Bloonarius1", 2), ("Special", "DiamondBloon", 2), ("Special", "Golden", 1)]);
    }

    #[test]
    fn bloon_view_shows_one_child_card_per_child_bloon_with_its_count() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let mut e = ModEditor::load(&root, HashMap::new());
        if e.t_children.is_none() || e.bloon_view.is_none() {
            return;
        }
        let b = |id: &str, kids: &[&str]| serde_json::json!({"id": id, "baseId": id, "fields": [], "children": kids});
        e.catalog = serde_json::from_value(serde_json::json!({"bloons": [b("Moab", &["Ceramic", "Ceramic", "Ceramic", "Ceramic"]), b("Ceramic", &[])]})).ok();
        let moab = e.catalog.as_ref().unwrap().bloons[0].clone();
        e.sel = Some(Sel::Simple { kind: Kind::Bloon, entity: moab });
        e.view = View::Entity;
        e.rebuild = true;
        e.bind();
        let n = e.node.as_ref().unwrap();
        let card = n.find(&format!("{EDITS}/Children/C0")).expect("a child card");
        assert_eq!(card.find("EditAmountLayout/AmountText").and_then(|t| t.txt.as_ref()).map(|t| t.text.as_str()), Some("4"));
        assert!(n.find(&format!("{EDITS}/Children/C1")).is_none());
    }

    #[test]
    fn bloon_view_shows_a_visual_state_card_per_damage_state_with_its_health() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let mut e = ModEditor::load(&root, HashMap::new());
        if e.t_states.is_none() || e.bloon_view.is_none() {
            return;
        }
        let st = |d: &str, h: f64| serde_json::json!({"display": d, "health": h, "sprite": format!("Bloons/{d}")});
        e.catalog = serde_json::from_value(serde_json::json!({"bloons": [{"id": "Ceramic", "baseId": "Ceramic", "fields": [],
            "states": [st("CeramicDamage1", 0.800000011920929), st("CeramicDamage2", 0.6000000238418579)]}]})).ok();
        let c = e.catalog.as_ref().unwrap().bloons[0].clone();
        e.sel = Some(Sel::Simple { kind: Kind::Bloon, entity: c });
        e.view = View::Entity;
        e.rebuild = true;
        e.bind();
        let n = e.node.as_ref().unwrap();
        let text = |p: &str| n.find(&format!("{EDITS}/VisualStates/{p}")).and_then(|t| t.txt.as_ref()).map(|t| t.text.clone());
        assert_eq!(text("S0/HealthParameter/AmountText").as_deref(), Some("80%"));
        assert_eq!(text("S1/HealthParameter/AmountText").as_deref(), Some("60%"));
        assert!(n.find(&format!("{EDITS}/VisualStates/S2")).is_none());
    }

    #[test]
    fn bloon_variants_follow_rebuild_variant_options() {
        let mut e = ModEditor::load(Path::new("no-such-extraction"), HashMap::new());
        let b = |id: &str, base: &str, groups: &[&str]| serde_json::json!({"id": id, "baseId": base, "groups": groups, "fields": []});
        e.catalog = serde_json::from_value(serde_json::json!({"bloons": [
            b("Red", "Red", &[]), b("RedRegrowCamo", "Red", &["Camo", "Regrow"]), b("RedCamo", "Red", &["Camo"]),
            b("Bloonarius1", "Bloonarius", &["Moab", "Boss"]), b("Bloonarius2", "Bloonarius", &["Moab", "Boss"]),
            b("BloonariusElite2", "Bloonarius", &["Moab", "Boss"])]})).ok();
        let find = |id: &str| e.catalog.as_ref().unwrap().bloons.iter().find(|x| x.id == id).cloned().unwrap();
        // The .cctor's order (base, regrow, fortified, camo, ..., regrow+camo), the ones that exist.
        let v = e.bloon_variants(&find("RedCamo"));
        assert_eq!(v.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["Red", "RedCamo", "RedRegrowCamo"]);
        assert_eq!(v.iter().map(|x| x.selected).collect::<Vec<_>>(), [false, true, false]);
        assert_eq!(v[0].label, "Standard");
        assert_eq!(v[2].label, "Regrow Camo");
        // A boss: the Elite switch (to the same tier), then tiers 1..5 of its own kind.
        let v = e.bloon_variants(&find("Bloonarius2"));
        assert_eq!(v.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["BloonariusElite2", "Bloonarius1", "Bloonarius2"]);
        assert!(v[0].elite_toggle && !v[0].selected && v[2].selected);
    }

    #[test]
    fn the_editor_loads_from_the_games_prefabs_when_present() {
        // (Only where an extraction with the Mod Editor's prefabs exists: the test machine's.)
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("ui/prefabs/ComponentTowerView.json").is_file() {
            return;
        }
        let e = ModEditor::load(&root, HashMap::new());
        assert!(e.available());
        assert!(e.t_slider.is_some() && e.t_tag.is_some() && e.t_tile.is_some() && e.t_upgrade.is_some());
        assert!(e.node.as_ref().and_then(|n| n.find("ModPackageView/CloseBtn")).is_some());
    }

    #[test]
    fn clicking_outside_side_panel_dismisses_instead_of_clicking_through() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("ui/prefabs/ComponentTowerView.json").is_file() {
            return;
        }
        let mut editor = ModEditor::load(&root, HashMap::new());
        editor.view = View::Browse;
        editor.side = true;
        editor.bind();
        let mut tree = editor.node.take().unwrap();
        assert!(tree.rect("GameEditorEntityView/BG/OverlayDismissBackdrop").is_some());
        tree.find_mut(SIDE).unwrap().screen = Rect::new(0., 100., 300., 500.);
        // RailBloonBtn sits inside the viewport, but outside `SIDE`; it must NOT fire when `side` is open.
        tree.find_mut(&format!("{RAIL}/RailBloonBtn")).unwrap().screen = Rect::new(500., 200., 120., 60.);
        assert_eq!(editor.rail, Rail::Monkeys);
        assert!(editor.click_at(&mut tree, vec2(520., 220.)).is_none());
        assert!(!editor.side, "outside click should dismiss the side panel");
        assert_eq!(editor.rail, Rail::Monkeys, "outside click must not click through to browse rail");
        editor.node = Some(tree);
    }

    #[test]
    fn opening_a_seed_from_side_panel_targets_its_entity_and_closes_side_panel() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let dir = pkg::catalog_dir(&root);
        let Some(catalog) = Catalog::load(&dir) else { return };
        let Some(family) = Family::load(&dir, "DartMonkey") else { return };
        let t = &family.tiers[0];
        let Some(proj) = t.weapons.first().and_then(|w| w.projectile.clone()) else { return };
        let target = Target { kind: Kind::Tower, name: t.name.clone(), base: family.id.clone(), guid: t.guid.clone(), tiers: t.tiers3() };
        let mut editor = ModEditor::load(&root, HashMap::new());
        editor.catalog = Some(catalog);
        editor.draft = Draft::new("Seed jump test");
        editor.draft.toggle_seed(&target, &proj, "behaviors", "homing", false, Reach::Direct);
        editor.side = true;
        editor.open_seed(0);
        assert!(!editor.side);
        assert!(matches!(editor.sel, Some(Sel::Tower { ref family, tier: 0 }) if family.id == "DartMonkey"));
    }

    #[test]
    fn portraits_resolve_for_heroes_and_all_paragon_naming_styles() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        let dir = pkg::catalog_dir(&root);
        if !root.join("ui/portraits/Quincy/QuincyPortrait.png").is_file() {
            return;
        }
        if let Some(quincy) = Family::load(&dir, "Quincy") {
            let lvl1 = find_tower_portrait(&root, "Quincy", &quincy.tiers[0], true).unwrap();
            assert_eq!(lvl1.file_name().unwrap().to_string_lossy(), "QuincyPortrait.png");
            let lvl10 = quincy.tiers.iter().find(|t| t.tiers3()[0] == 10).unwrap();
            let p10 = find_tower_portrait(&root, "Quincy", lvl10, true).unwrap();
            assert_eq!(p10.file_name().unwrap().to_string_lossy(), "QuincyPortraitLvl10.png");
        }
        for tower in ["BoomerangMonkey", "EngineerMonkey", "SpikeFactory", "WizardMonkey"] {
            if let Some(fam) = Family::load(&dir, tower) {
                if let Some(paragon) = fam.tiers.iter().find(|t| t.paragon) {
                    let p = find_tower_portrait(&root, tower, paragon, false);
                    assert!(p.is_some(), "missing paragon portrait for {tower}");
                }
            }
        }
    }

    #[test]
    fn deleting_a_created_mod_removes_its_imported_folder_and_report_entry() {
        let base = std::env::temp_dir().join(format!("rrbtd6-mod-delete-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("local_extracted");
        std::fs::create_dir_all(&root).unwrap();
        let mut editor = ModEditor::load(&root, HashMap::new());
        let mut draft = Draft::new("Delete Test");
        draft.id = "deleteme123".into();
        let created_path = draft.save(&root).unwrap();
        let mods = crate::modding::directory(&root);
        let imported_dir = mods.join("btd6-delete-test");
        std::fs::create_dir_all(&imported_dir).unwrap();
        std::fs::write(imported_dir.join(".btd6_official.json"), json!({"source": created_path.to_string_lossy()}).to_string()).unwrap();
        std::fs::write(mods.join(".btd6_official_import.json"), json!({"imported": [{"id": "btd6-delete-test", "source": created_path.to_string_lossy()}], "skipped": []}).to_string()).unwrap();
        editor.saved = Some(created_path.clone());
        editor.draft = draft;
        let closed = editor.delete();
        assert!(matches!(closed, Some(Closed::Deleted(ref ids)) if ids == &vec!["btd6-delete-test".to_owned()]));
        assert!(!created_path.exists());
        assert!(!imported_dir.exists());
        let report: serde_json::Value = serde_json::from_slice(&std::fs::read(mods.join(".btd6_official_import.json")).unwrap()).unwrap();
        assert!(report["imported"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// Resolves the UI portrait PNG path for a tower, paragon, or hero level.
fn find_tower_portrait(root: &Path, family_id: &str, t: &Tier, hero: bool) -> Option<PathBuf> {
    let dir = root.join("ui/portraits").join(family_id);
    let pngs: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    if t.paragon {
        return pngs.into_iter().find(|p| {
            p.file_name().is_some_and(|s| {
                let s = s.to_string_lossy();
                s.contains("Paragon") && !s.contains("SentryParagon")
            })
        });
    }
    let [a, b, c] = t.tiers3();
    if hero {
        let base_stem = format!("{family_id}Portrait");
        let lvl_prefix = format!("{base_stem}Lvl");
        return pngs
            .into_iter()
            .filter_map(|p| {
                let stem = p.file_stem()?.to_string_lossy();
                let lvl = if stem == base_stem {
                    1
                } else if let Some(rest) = stem.strip_prefix(&lvl_prefix) {
                    rest.parse::<i64>().ok()?
                } else {
                    return None;
                };
                (lvl <= a).then_some((lvl, p))
            })
            .max_by_key(|(lvl, _)| *lvl)
            .map(|(_, p)| p);
    }
    let key = format!("{a}{b}{c}-");
    pngs.into_iter()
        .find(|p| p.file_name().is_some_and(|s| s.to_string_lossy().starts_with(&key)))
}

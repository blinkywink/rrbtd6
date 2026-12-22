//! The out-of-game screens, from the game's own UI scenes (tools/assets/dump_ui_prefab.py
//! `scenefile:`): MainMenuUi (over the MainMenuWorld island), MapSelectUI, DifficultySelectUI
//! and ModeSelectUI, with CommonForegroundUI's back button. Choosing a map, a difficulty and a
//! mode starts a game.
//!
//! Scene layouts and CommonPanel controls follow the original data; account services and
//! progression are not yet bound to these UI shells.

#[path = "menu_pages.rs"]
mod menu_pages;
#[path = "coop_session.rs"]
mod coop_session;
#[path = "coop_menu.rs"]
pub(crate) mod coop_menu;
#[path = "loading.rs"]
mod loading;
#[path = "home_world.rs"]
pub(crate) mod home_world;
#[path = "account_preview.rs"]
pub(crate) mod account_preview;
#[path = "event_details.rs"]
mod event_details;
#[path = "home_events.rs"]
pub(crate) mod home_events;
#[path = "profile_browser.rs"]
mod profile_browser;
#[path = "jukebox.rs"]
pub(crate) mod jukebox;
#[path = "mod_browser.rs"]
pub(crate) mod mod_browser;
#[path = "save_warning.rs"]
mod save_warning;
#[path = "button_motion.rs"]
mod button_motion;
pub use menu_pages::MenuPage;
use crate::hud::Hud;
use crate::uitree::{draw_tree, Ctx, Node, Rt, R};
use macroquad::prelude::*;
use std::path::{Path, PathBuf};

const MONKEYS: &str = "MainMenuCanvas/MonkeySelectScreen";

const HERO: &str = "Canvas/HeroDetailsScreen";
const SKIN_GRID: &str = "Canvas/HeroDetailsScreen/RightSideGroup/SkinButtons/Viewport/Content";
const HERO_LEVELS: &str = "Canvas/HeroDetailsScreen/UpgradeDescriptions/UpgradesScrollExpand/Viewport/Upgrades";
const HERO_GRID: &str = "Canvas/HeroDetailsScreen/LeftSideGroup/VerticalGroup/HeroSelectButtons/SelectHero/Heroes";

const MAIN: &str = "MainMenuCanvas/MainMenu";
const MAPS: &str = "MapSelectCanvas/MapSelectScreen";
const DIFF: &str = "DifficultySelectCanvas/DifficultySelectScreen";
const MODES: &str = "ModeSelectCanvas/ModeSelectScreen";
const FORE: &str = "Canvas/ForegroundScreen";
/// The CommonForeground controls each screen's CommonPanel turns on; off until a screen asks.
/// 58.0 stacks Mod Manager, Perks and Change Hero in ButtonsLayoutGroup (a VerticalLayoutGroup).
/// Social Season Perks are removed (DEVIATIONS.md 10). 58.0's all-mods switch (ExtraSettings/Mods)
/// stays, shown only with Show Mods Button (CanSeeMods; DEVIATIONS.md 7).
pub(crate) const FORE_HIDDEN: [&str; 8] = ["Heading", "CashInfo", "Knowledge", "ButtonsLayoutGroup/ChangeHeroButton",
    "ButtonsLayoutGroup/Perks", "ButtonsLayoutGroup/ModManager", "ButtonsLayoutGroup/ModManager/ModManagerButton/UpdatePip",
    "ExtraSettings"];
const SETTINGS: &str = "Canvas/SettingsScreen";
const ACC: &str = "Canvas/AccessibilitySettings";
const HOTKEYS: &str = "Canvas/HotkeysScreen";
const HK_CONTENT: &str = "Canvas/HotkeysScreen/Scroll/Viewport/Content";
const ACC_VIEW: &str = "Canvas/AccessibilitySettings/Panel/Scroll/Viewport";
const ACC_CONTENT: &str = "Canvas/AccessibilitySettings/Panel/Scroll/Viewport/Content";
/// AccessibleRangeCircles' options, in Advanced.range_circle order, with their loc keys.
const RANGE_CIRCLES: [(&str, &str); 4] = [("DefaultTexture", "AccessibilityRangeCircleDefault"), ("HighContrast", "AccessibilityRangeCircleHC"),
    ("ColourBlind", "AccessibilityRangeCircleCB"), ("CBHighContrast", "AccessibilityRangeCircleHCCB")];
/// The original's on/off rows: (row, the group holding its Anim toggle).
const ACC_TOGGLES: [(&str, &str); 4] = [("AmbientMapFx", "Ambient"), ("TowerSnapping", "TowerSnapping"),
    ("NumericalAbilityTimers", "NumericalAbilityTimers"), ("CashSpent", "ToggleGroup")];
/// Map select tabs, by MapDetails.difficulty.
const TIERS: [&str; 4] = ["BeginnerBtn", "IntermediateBtn", "AdvancedBtn", "ExpertBtn"];
const DIFFICULTIES: [&str; 3] = ["Easy", "Medium", "Hard"];
/// Each difficulty's mode buttons (ModeSelectScreen) -> game.json mode name.
pub(crate) const MODE_BUTTONS: [&[(&str, &str)]; 3] = [
    &[("Standard", "Easy"), ("PrimaryOnly", "Easy PrimaryOnly"), ("Deflation", "Easy Deflation"), ("Sandbox", "Easy Sandbox")],
    &[("Standard", "Medium"), ("MilitaryOnly", "Medium MilitaryOnly"), ("Apopalypse", "Medium Apopalypse"),
      ("Reverse", "Medium Reverse"), ("Sandbox", "Medium Sandbox")],
    &[("Standard", "Hard"), ("MagicOnly", "Hard MagicOnly"), ("DoubleHpMoabs", "Hard DoubleMoabHealth"), ("HalfCash", "Hard HalfCash"),
      ("AlternateBloonsRounds", "Hard AlternateBloonsRounds"), ("Impoppable", "Impoppable"), ("Clicks", "CHIMPS"), ("Sandbox", "Hard Sandbox")],
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Main,
    Loading,
    Menu(MenuPage),
    Maps,
    Heroes,
    Monkeys,
    Upgrades,
    Difficulty,
    Modes,
    Settings,
    /// Our own options (ExtraSettingsUI's look): see advanced.rs.
    Advanced,
    /// HotkeysUI: rebind tower and gameplay keys.
    Hotkeys,
    /// ExtraSettingsUI (Settings > Extras): Double Cash, Fast Track and the size modes.
    Extras,
    /// LanguageSelectUI (Settings > Language): lang.rs.
    Language,
}

/// A single-player Custom match's setup while the rules editor and the map pickers edit it.
#[derive(Clone, Debug)]
pub struct SoloCustom {
    rules: rrbtd6_coop::Challenge,
    mods: Vec<String>,
    /// The map's directory key (a custom map's `custommap:<code>` key).
    map: String,
}
/// The overwrite popup's map for a Custom match (a token, not a map: save_warning's Play outcome).
const CUSTOM_OVERWRITE: &str = "\u{1}custom-match";
/// What Start does on the Custom Match screen: a saved Custom match is replaced only after the
/// game's overwrite popup is confirmed.
enum CustomStart { Play(crate::community_index::Planned), Confirm(crate::community_index::Planned) }
fn start_custom(saved: bool, planned: crate::community_index::Planned) -> CustomStart {
    if saved { CustomStart::Confirm(planned) } else { CustomStart::Play(planned) }
}

/// The Custom Match screen's own parts on the difficulty screen: a title, the setup summary,
/// and Edit Match / Start (the game's long blue and green buttons).
fn custom_match_nodes(m: &mut Node) {
    if m.find(&format!("{DIFF}/EditMatch")).is_some() { return; }
    let Some(text) = m.find(&format!("{DIFF}/ContinueSavedGame/Title")).cloned() else { return };
    let rect = |pos: [f32; 2], size: [f32; 2]| serde_json::json!({"anchor_min": [0.5, 0.5], "anchor_max": [0.5, 0.5], "pos": pos, "size": size, "pivot": [0.5, 0.5], "scale": [1.0, 1.0]});
    let label = |name: &str, s: &str, pos: [f32; 2], size: [f32; 2], max: f32| {
        let mut t = text.clone();
        t.name = name.into();
        t.active = true;
        t.rt.amin = vec2(0.5, 0.5); t.rt.amax = vec2(0.5, 0.5); t.rt.pivot = vec2(0.5, 0.5);
        t.rt.pos = vec2(pos[0], pos[1]); t.rt.size = vec2(size[0], size[1]);
        if let Some(x) = t.txt.as_mut() { x.text = s.to_owned(); x.auto = true; x.min = 30.0; x.max = max; x.h = 2; }
        t
    };
    let button = |name: &str, sprite: &str, s: &str, pos: [f32; 2]| {
        let mut b = Node::from_json(&serde_json::json!({"name": name, "active": true, "rect": rect(pos, [900.0, 300.0]),
            "comps": [{"type": "Image", "enabled": true, "sprite": sprite, "m_Type": 1}]}));
        b.children.push(label("Label", s, [0.0, 0.0], [760.0, 160.0], 110.0));
        b
    };
    let Some(screen) = m.find_mut(DIFF) else { return };
    screen.children.push(label("CustomTitle", "Custom Match", [0.0, 760.0], [1800.0, 200.0], 170.0));
    screen.children.push(label("CustomSummary", "", [0.0, 580.0], [2200.0, 120.0], 90.0));
    screen.children.push(button("EditMatch", "BlueBtnLong", "Edit Match", [-520.0, 260.0]));
    screen.children.push(button("StartMatch", "GreenBtnLong", "Start", [520.0, 260.0]));
}

const CUSTOM_BTN: &str = "CustomMatchBtn";

pub enum FrontAction {
    /// Start a game: map directory key and game.json mode name.
    Play { map: String, mode: String },
    /// Continue the map's own save (saved_games.rs): map directory key.
    /// `mods`: after the mod-choice popup, the save's mods (true) or the current ones.
    Continue { map: String, mods: Option<bool> },
    /// Start a community challenge (the Content Browser's Challenges tab): map directory key,
    /// game.json mode name and its rules (community_index.rs).
    PlayChallenge(crate::community_index::Planned),
    /// The single-player Custom match (the maps screen's button): its map, mode, rules and mods;
    /// it has its own save slot (saved_games::CUSTOM_KEY).
    PlayCustom(crate::community_index::Planned),
    /// Continue the Custom match's save: its setup comes back with it.
    ContinueCustom,
    Coop(rrbtd6_coop::MatchStart),
    Quit,
    Jukebox(jukebox::Change),
    Mods(Vec<String>),
    ModSettings(crate::modding::Overrides),
    ReturnToPause,
    SelectHero(String),
    SelectSkin { hero: String, skin: String },
    /// Settings sliders: (music, sound effects, hero voice), each 0..=1.
    Volume([f32; 3]),
    /// Cursor size slider: the cursor's scale (0.5 ..= 1.5).
    CursorScale(f32),
    /// Settings > Language picked another language (its NinjaKiwi.Localization.Language value).
    Language(i64),
    /// The Advanced page changed a setting.
    Advanced(crate::advanced::Advanced),
    /// A hotkey was rebound (or defaults restored).
    Hotkeys(crate::keybinds::Keybinds),
}

/// Settings slider rows, in `FrontEnd::sliders` order (cursor speed only moves a gamepad's
/// cursor, so it's hidden).
const SLIDER_ROWS: [&str; 4] = ["MusicBG", "FXBG", "VOICEBG", "CursorScale"];

#[derive(serde::Deserialize, Clone)]
pub struct MapEntry {
    pub id: String,
    pub difficulty: usize,
    #[serde(default)]
    pub sprite: Option<String>,
}

#[derive(Clone, Copy, Default)]
struct ScrollState { offset: f32, velocity: f32 }

struct ScrollDrag { region: usize, start: Vec2, last: Vec2, moved: bool }

#[derive(Clone, Copy)]
struct ScrollInput { pointer: Vec2, pressed: bool, held: bool, released: bool, wheel: f32, dt: f32, scale: f32 }

impl ScrollState {
    /// Drag ownership prevents a drag in one viewport from activating another list.
    fn update(&mut self, drag: &mut Option<ScrollDrag>, region: usize, area: Rect, limit: f32, input: ScrollInput) -> bool {
        let inside = area.w > 0.0 && area.h > 0.0 && area.contains(input.pointer);
        let dt = input.dt.clamp(0.0001, 0.1);
        let mut click = false;
        if input.pressed && inside && drag.is_none() {
            *drag = Some(ScrollDrag { region, start: input.pointer, last: input.pointer, moved: false });
            self.velocity = 0.0;
        }
        let owned = drag.as_ref().is_some_and(|d| d.region == region);
        if owned {
            let d = drag.as_mut().unwrap();
            d.moved |= d.start.distance_squared(input.pointer) >= 25.0;
            if d.moved && (input.held || input.released) {
                let delta = (d.last.y - input.pointer.y) / input.scale;
                self.offset += delta;
                self.velocity += (delta / dt - self.velocity) * (dt * 10.0).min(1.0);
            }
            d.last = input.pointer;
            if input.released || !input.held {
                click = input.released && !d.moved && inside;
                *drag = None;
            }
        } else {
            // Original ScrollRects use inertia with decelerationRate .135.
            self.velocity *= 0.135_f32.powf(dt);
            if self.velocity.abs() < 1.0 { self.velocity = 0.0; }
            self.offset += self.velocity * dt;
        }
        if inside && input.wheel != 0.0 {
            // Source HeroDetailsUI ScrollRect.scrollSensitivity = 150 canvas units.
            self.offset -= input.wheel * 150.0;
            self.velocity = 0.0;
        }
        let bounded = self.offset.clamp(0.0, limit.max(0.0));
        if bounded != self.offset { self.velocity = 0.0; }
        self.offset = bounded;
        click
    }
}

fn scroll_limit(tree: &Node, viewport: &str, content: &str, scale: f32) -> f32 {
    let Some(view) = tree.rect(viewport) else { return 0.0 };
    let Some(content) = tree.find(content) else { return 0.0 };
    ((content.unclipped_screen.h - view.h) / scale).max(0.0)
}

/// Where the list box ends and the rows' view starts, of the panel's width.
const ADV_SPLIT: f32 = 0.20;
/// The panel is as wide as Hotkeys' (3815 of the 3840-unit canvas).
const ADV_PANEL_W: f32 = 3815.0;
/// The section list's flat rows (no BTD6 vertical tab list is extracted, so: the inset panel as
/// background, white text dimmed like an Extras switch off, thin grey lines between, the selected row white).
const ADV_ROW_H: f32 = 150.0;
/// The sections, each with its options (by title) in order. The game's own rows (Accessibility)
/// are the first section's; titles not listed here go to it too.
const ADV_LAYOUT: [(&str,&[&str]);7] = [
    ("Accessibility",&[]),
    ("Display",&["Fullscreen","Window Size","VSync","FPS Limit","Limit FPS In Background","Mute in Background","Pause When Unfocused","Show FPS"]),
    ("Graphics",&["Render Scale","Sharpening","Anti-aliasing"]),
    ("Visuals",&["Bloon Size","Boss Size","Monkey Size","Map Decorations"]),
    ("Interface",&["Show Performance Stats","Show Hotkeys On Shop","Scroll Maps with Mouse Wheel","Hide Double Cash Button","Hide Fast Track Button","Show Other Players' Custom Pictures"]),
    ("Main Menu",&["Skip Startup Screen","Hide Mailbox Button","Hide Boss Button","Custom Match Button"]),
    ("Mods",&["Show Mods Button","Auto-update Mods"]),
];
/// The open dropdown row's list, the last of the Advanced rows' content.
const ADV_LIST: &str = "DropdownList";
const ADV_PAD: f32 = 30.0;
const ADV_ROW_GAP: f32 = 22.0;

fn row_title(row:&crate::advanced::Row)->&'static str{
    use crate::advanced::Row;
    match row{Row::Toggle(t,..)|Row::Slider(t,..)|Row::Dropdown(t,..)=>t}
}

/// (section, place within it) of a content row: "Ours<i>" is rows[i], the rest are the game's.
fn advanced_row_section(name:&str,rows:&[crate::advanced::Row])->(usize,usize){
    let title=name.strip_prefix("Ours").and_then(|v|v.parse::<usize>().ok()).and_then(|i|rows.get(i)).map(row_title);
    title.and_then(|t|ADV_LAYOUT.iter().enumerate().find_map(|(s,(_,list))|list.iter().position(|x|*x==t).map(|k|(s,k)))).unwrap_or((0,0))
}

/// The left pane's box, a child of the panel beside the rows' Scroll.
const ADV_BOX: &str = "Canvas/AccessibilitySettings/Panel/SectionBox";

/// Two panes: the section list on the left (flat rows, the selected one's text white, the rest dimmed), the
/// selected section's rows on the right, one full-width row each, placed here (not by the layout
/// group), the content as tall as they are.
fn advanced_sections(tree:&mut Node,selected:usize,rows:&[crate::advanced::Row]){
    if let Some(content)=tree.find_mut(ACC_CONTENT){
        let mut y=ADV_ROW_GAP;
        for row in &mut content.children{
            if row.name==ADV_LIST{continue;}
            row.active=advanced_row_section(&row.name,rows).0==selected;
            if !row.active{continue;}
            row.ignore_layout=true;
            row.rt.amin=vec2(0.0,1.0);row.rt.amax=vec2(0.0,1.0);row.rt.pivot=vec2(0.0,1.0);
            row.rt.size.x=ADV_ROW_W;row.rt.pos=vec2(ADV_PAD,-y);
            y+=row.rt.size.y+ADV_ROW_GAP;
        }
        // (The layout group's bottom padding.)
        content.rt.size.y=y+170.0-ADV_ROW_GAP;
    }
    // The selected row's text is white, the others dimmed like an Extras switch off (a little
    // lighter under the mouse).
    let mouse=vec2(mouse_position().0,mouse_position().1);
    for i in 0..ADV_LAYOUT.len(){
        let row=format!("{ADV_BOX}/Section{i}");
        let hover=tree.rect(&row).is_some_and(|r|r.contains(mouse))&&!crate::uitree::input_blocked();
        tree.set_text_color(&format!("{row}/Label"),if i==selected{WHITE}else if hover{Color::from_rgba(228,188,140,255)}else{Color::from_rgba(205,152,97,255)});
    }
}

/// Lays the panes out in the panel (BTD6's MainBgPanel, widened to Hotkeys' width): the list box over
/// its left fifth, the rows' view (BrownInsertPanel) over the rest, the same inset on both. The list's
/// buttons are the panel's OK button, recoloured per section.
fn advanced_panes(m:&mut Node){
    // Stretched anchors: offset = (left - right) / 2, size delta = -(left + right).
    let pane=|n:&mut Node,from:f32,left:f32,right:f32|{
        n.rt.amin.x=from;n.rt.amax.x=if from==0.0{ADV_SPLIT}else{1.0};
        n.rt.pos.x=(left-right)*0.5;n.rt.size.x= -(left+right);n.rt.pivot.x=0.5;
    };
    let Some(mut list)=m.find(ACC_VIEW).cloned() else{return};
    let Some(button)=m.find(&format!("{ACC}/Panel/OkBtn")).cloned() else{return};
    // (The right inset keeps room for the scrollbar.)
    if let Some(v)=m.find_mut(ACC_VIEW){pane(v,ADV_SPLIT,20.0,74.0);}
    pane(&mut list,0.0,40.0,20.0);
    list.name="SectionBox".into();list.children.clear();list.clip=true;
    for (i,(name,_)) in ADV_LAYOUT.iter().enumerate(){
        let mut b=button.clone();
        b.name=format!("Section{i}");
        b.button=false;
        if let Some(img)=b.img.as_mut(){img.sprite=Some("SmallSquareWhite".into());img.atlas=None;img.kind=0;img.color=Color::from_rgba(255,255,255,0);}
        b.rt.amin=vec2(0.0,1.0);b.rt.amax=vec2(1.0,1.0);b.rt.pivot=vec2(0.5,1.0);
        b.rt.pos=vec2(0.0,-20.0-i as f32*ADV_ROW_H);b.rt.size=vec2(-40.0,ADV_ROW_H);
        b.set_text("Label",&crate::lang::ours(name));
        if let Some(l)=b.find_mut("Label"){
            l.rt.pos=vec2(30.0,0.0);l.rt.size=vec2(-90.0,0.0);
            if let Some(t)=l.txt.as_mut(){t.h=1;}
        }
        // A thin line under the row, and the selected row's accent edge.
        let bar=|name:&str,amin:Vec2,amax:Vec2,pivot:Vec2,size:Vec2,color:Color|{
            let mut n=b.clone();n.name=name.into();n.children.clear();n.txt=None;n.button=false;n.click=None;
            n.rt.amin=amin;n.rt.amax=amax;n.rt.pivot=pivot;n.rt.pos=Vec2::ZERO;n.rt.size=size;
            if let Some(img)=n.img.as_mut(){img.color=color;}
            n
        };
        let line=bar("Line",vec2(0.0,0.0),vec2(1.0,0.0),vec2(0.5,0.0),vec2(-30.0,3.0),Color::from_rgba(255,255,255,45));
        b.children.push(line);
        list.children.push(b);
    }
    if let Some(panel)=m.find_mut(&format!("{ACC}/Panel")){
        panel.rt.size.x=ADV_PANEL_W;
        panel.children.insert(1.min(panel.children.len()),list);
    }
}

/// The open dropdown row's list (or none): its options from the template item, the selected one
/// marked, shrunk or grown to them, placed under its dropdown (TMP_Dropdown.Show), or above it
/// when it would leave the rows' view. It is clipped by the view like the rows.
fn advanced_dropdown_list(tree:&mut Node,rows:&[crate::advanced::Row],open:Option<usize>){
    let open=open.and_then(|i|match rows.get(i){Some(crate::advanced::Row::Dropdown(_,k,o,_))=>Some((i,*k,o)),_=>None});
    let dd=open.and_then(|(i,..)|tree.find(&format!("{ACC_CONTENT}/Ours{i}/ToggleGroup/Dropdown")).map(|n|(n.unclipped_screen,n.rt.size.x)));
    let content=tree.find(ACC_CONTENT).map(|n|n.unclipped_screen);
    let view=tree.rect(ACC_VIEW);
    let Some(list)=tree.find_mut(&format!("{ACC_CONTENT}/{ADV_LIST}")) else{return};
    list.active=false;
    let (Some((_,k,options)),Some((ds,dw)),Some(cs))=(open,dd,content) else{return};
    if ds.w<=0.0{return;}
    let Some(group)=list.find_mut("Viewport/Content") else{return};
    let Some(item)=group.children.first().cloned() else{return};
    let h=item.rt.size.y.max(1.0);
    group.rt.size.y=h*options.len() as f32;
    group.children=options.iter().enumerate().map(|(j,label)|{
        let mut row=item.clone();row.name=format!("Option{j}");row.active=true;
        row.rt.pos.y=-(j as f32)*h;row.set_text("Item Label",&crate::lang::ours(label));
        row.set_active("Item Selected",j==k);row
    }).collect();
    list.rt.size=vec2(dw,h*options.len() as f32);
    // Screen px per canvas unit, from the dropdown's own width.
    let u=ds.w/dw.max(1.0);
    let lh=list.rt.size.y*u;
    let top=if view.is_none_or(|v|ds.bottom()+lh<=v.bottom()){ds.bottom()}else{ds.y-lh};
    list.rt.pos=vec2((ds.x-cs.x)/u,-(top-cs.y)/u);
    list.active=true;
}

const EXTRAS_VIEW: &str = "Canvas/ExtraSettingsScreen/Panel/Viewport";
const EXTRAS_CONTENT: &str = "Canvas/ExtraSettingsScreen/Panel/Viewport/Content";

/// ExtraSettingsScreen.Open / Toggle* (VERIFIED-DECOMP @0x180cefec0, @0x180cf0540...): each
/// ExtraSettingsPanel shown while its mode is unlocked (all are here; Double Cash and Fast Track
/// unless Advanced hides them), its switch showing ProfileModel's ...Active flag, a click
/// flipping it. The Toggle controller's ToggleOn / ToggleOff ends (the label dims when off).
/// Returns whether a setting changed.
fn extras_update(m: &mut Node, adv: &mut crate::advanced::Advanced, scroll: &mut f32, s: f32) -> bool {
    let mut changed = false;
    for (name, hidden, on) in [("DoubleCashPanel", adv.hide_double_cash, adv.double_cash_enabled),
        ("FastTrackPanel", adv.hide_fast_track, adv.fast_track_enabled)] {
        let p = format!("{EXTRAS_CONTENT}/{name}");
        m.set_active(&p, !hidden);
        let clicked = !hidden && m.clicked(&format!("{p}/Anim/HitBox"));
        if clicked {
            if name == "DoubleCashPanel" { adv.double_cash_enabled = !on } else { adv.fast_track_enabled = !on }
            changed = true;
        }
        extras_toggle(m, &format!("{p}/Anim"), on ^ clicked);
    }
    let on = adv.extras();
    for (k, name) in ["BigBloonsPanel", "SmallBloonsPanel", "BigMonkeysPanel", "SmallMonkeysPanel", "SmallBossesPanel"].iter().enumerate() {
        let anim = format!("{EXTRAS_CONTENT}/{name}/Anim");
        let clicked = m.clicked(&format!("{anim}/HitBox"));
        if clicked {
            adv.toggle_extra(k);
            changed = true;
        }
        extras_toggle(m, &anim, on[k] ^ clicked);
    }
    // ScrollRect: the wheel moves the panels (sensitivity as Advanced's).
    let limit = scroll_limit(m, EXTRAS_VIEW, EXTRAS_CONTENT, s);
    *scroll = (*scroll - crate::hud::wheel_notches() * 150.0).clamp(0.0, limit);
    if let Some(cn) = m.find_mut(EXTRAS_CONTENT) {
        cn.rt.pos.y = *scroll;
    }
    changed
}

fn extras_toggle(tree: &mut Node, path: &str, on: bool) {
    advanced_toggle(tree, path, on);
    if !on
        && let Some(label) = tree.find_mut(&format!("{path}/TxtOn")).and_then(|n| n.txt.as_mut()) {
            label.color = Color::from_rgba(205, 152, 97, 255);
        }
}

fn advanced_toggle(tree:&mut Node,path:&str,on:bool){
    // ToggleOn/ToggleOff endpoints from the original Toggle controller.
    if let Some(bg)=tree.find_mut(&format!("{path}/Bg")).and_then(|n|n.img.as_mut()){
        bg.color=if on{Color::from_rgba(129,255,0,255)}else{Color::from_rgba(56,32,15,255)};
    }
    if let Some(knob)=tree.find_mut(&format!("{path}/BtnOn")){
        knob.rt.pos.x=if on{80.0}else{-80.0};
        if let Some(img)=knob.img.as_mut(){img.color=WHITE;}
    }
    // Every row's title is white, on or off (the original dims an off toggle's label to
    // (205,152,97); DEVIATIONS.md): the switch alone shows the state.
    if let Some(label)=tree.find_mut(&format!("{path}/TxtOn")).and_then(|n|n.txt.as_mut()){
        label.color=WHITE;
    }
}

/// Advanced rows' common layout (not the original's; DEVIATIONS.md): the title left-aligned at
/// ADV_LEFT on a 220-unit line at the row's top, its description under it (its text at the
/// same x), and the control (switch, slider and value, dropdown) right-aligned ADV_RIGHT from
/// the row's right edge. Rows are ADV_ROW_W wide (the prefab's are 2400, for the full-width list).
const ADV_LEFT:f32=50.0;
const ADV_RIGHT:f32=75.0;
const ADV_ROW_W:f32=2898.0;
const ADV_LINE:f32=220.0;
/// The slider's and its value's widths, and the gaps between title, slider and value.
const ADV_SLIDER_W:f32=1000.0;
const ADV_VALUE_W:f32=220.0;
const ADV_GAP:f32=40.0;
/// The Window Size dropdown's width.
const ADV_DROPDOWN_W:f32=760.0;

fn advanced_uniform_rows(content:&mut Node){
    for row in &mut content.children{
        if row.name==ADV_LIST{continue;}
        row.rt.size.x=ADV_ROW_W;row.le_min.x=ADV_ROW_W;
        if row.le_pref.x>0.0{row.le_pref.x=ADV_ROW_W;}
        if row.name.ends_with("Title"){continue;}
        // Sliders: the title on the line's left, the slider and its value at the right.
        let slider=row.children.iter().position(|c|c.find("Slider").is_some()&&c.find("Title").is_some());
        if let Some(i)=slider{
            let g=&mut row.children[i];
            g.rt.pos.y=0.0;g.rt.size.y=ADV_LINE;
            g.set_active("Icon",false);
            let value_left=ADV_RIGHT+ADV_VALUE_W+ADV_GAP;
            if let Some(t)=g.find_mut("Title"){
                t.rt.amin=vec2(0.0,0.0);t.rt.amax=vec2(0.0,1.0);t.rt.pivot=vec2(0.0,0.5);
                t.rt.pos=vec2(ADV_LEFT,0.0);
                t.rt.size=vec2(ADV_ROW_W-ADV_LEFT-value_left-ADV_SLIDER_W-ADV_GAP,0.0);
                if let Some(x)=t.txt.as_mut(){x.h=1;}
            }
            if let Some(sl)=g.find_mut("Slider"){
                sl.rt.amin=vec2(1.0,0.5);sl.rt.amax=vec2(1.0,0.5);sl.rt.pivot=vec2(1.0,0.5);
                sl.rt.pos=vec2(-value_left,0.0);sl.rt.size=vec2(ADV_SLIDER_W,150.0);
            }
            if let Some(p)=g.find_mut("PercentText"){
                p.rt.amin=vec2(1.0,0.5);p.rt.amax=vec2(1.0,0.5);p.rt.pivot=vec2(1.0,0.5);
                p.rt.pos=vec2(-ADV_RIGHT,0.0);p.rt.size=vec2(ADV_VALUE_W,200.0);
                if let Some(x)=p.txt.as_mut(){x.h=4;}
            }
            // The description as a toggle row's (CashSpent): 200 high under the line.
            for d in row.children.iter_mut().filter(|c|c.name.ends_with("Description")){
                d.rt.pos.y= -ADV_LINE;d.rt.size.y=200.0;
            }
            row.rt.size.y=440.0;
            if row.le_pref.y>0.0{row.le_pref.y=440.0;}
            if row.le_min.y>0.0{row.le_min.y=440.0;}
            continue;
        }
        // Toggles and the dropdown: the label (in the switch's Anim, 200 left of the row's
        // right edge) from ADV_LEFT to the control's left less a gap.
        let dropdown=row.find("ToggleGroup/Dropdown").is_some();
        let anim=row.children.iter_mut().find_map(|g|if g.find("Anim/TxtOn").is_some(){g.find_mut("Anim")}else{None});
        if let Some(anim)=anim{
            let centre=ADV_ROW_W-200.0;
            let control_left=if dropdown{ADV_ROW_W-ADV_RIGHT-ADV_DROPDOWN_W}else{centre-125.0};
            if let Some(t)=anim.find_mut("TxtOn"){
                let (l,r)=(ADV_LEFT-centre,control_left-ADV_GAP-centre);
                t.rt.pos.x=(l+r)*0.5;t.rt.size.x=r-l;
                if let Some(x)=t.txt.as_mut(){x.h=1;}
            }
            continue;
        }
        // Tower Range Circle: its title left-aligned too, the options centred under it.
        if let Some(t)=row.find_mut("Textures/Title"){
            t.rt.pos.x=0.0;t.rt.size.x=-2.0*ADV_LEFT;
            if let Some(x)=t.txt.as_mut(){x.h=1;}
        }
    }
}

pub struct FrontEnd {
    account_generation:u64,
    
    motion_screen:Option<Screen>,motion_began:Option<f64>,motion_pending:bool,
    /// Coming back to the maps without their entrance animation: the screen is put in its opened
    /// state once (else an entrance left part-way stays frozen, its lower maps still small).
    motion_snap:bool,
    screen_motions:Vec<(Screen,serde_json::Value,button_motion::ButtonMotion,&'static str,&'static str)>,
    dir: PathBuf,
    pub screen: Screen,
    main: Option<Node>,
    loading: Option<loading::LoadingScreen>,
    main_runtime: serde_json::Value,
    main_open_animation: Option<f64>,
    home_buttons:Option<button_motion::ButtonMotion>,
    pages: std::collections::HashMap<MenuPage, menu_pages::Page>,
    knowledge_category: usize,
    /// KnowledgeSkillTree pagePos / pageStartPos / pageTimer (page turns ease over pageTurnTime).
    knowledge_page: (f32,f32,f32),
    heroes_ui: Option<Node>,
    backdrop: Option<(u32, u32, crate::menus::Backdrop)>,
    catalog: Option<Box<crate::game::Game>>,
    monkeys: Option<Node>,
    monkey_set: usize,
    heroes: Vec<crate::data::ShopItem>,
    hero_index: usize,
    hero_from: Screen,
    hero_scrolls: [ScrollState; 3],
    hero_drag: Option<ScrollDrag>,
    hero_levels_expanded: bool,
    hero_level: usize,
    hero_runtime: serde_json::Value,
    hero_panel_animation: Option<(&'static str, f64)>,
    hero_open_animation: Option<f64>,
    hero_swap_animation: Option<f64>,
    hero_select_fx: Option<f64>,
    hero_bg: Option<String>,
    hero_data: serde_json::Value,
    hero_level_data: serde_json::Value,
    hero_materials: serde_json::Value,
    hero_skins: std::collections::HashMap<String,String>,
    skin_template: Option<Node>,
    skin_owner: Option<String>,
    hero_pattern: Option<HeroPattern>,
    menu_backgrounds: serde_json::Value,
    menu_patterns: std::collections::HashMap<String, HeroPattern>,
    pub selected_hero: Option<String>,
    maps: Option<Node>,
    /// Page pip template (`PagePipOff` / `On/PagePipOn`) for `MapSelectUI`'s `MapPips`.
    map_pip: Node,
    /// MapSelectUI animators by object path (ui/runtime/MapSelectUI.json), each as its own runtime.
    map_animators: std::collections::HashMap<String, serde_json::Value>,
    diff: Option<Node>,
    save_warning:save_warning::Warning,
    modes: Option<Node>,
    mods_room:bool,
    /// The Content Browser's custom map being chosen for: its entry (last in `list`) while Difficulty / Modes show.
    custom_map:Option<usize>,
    /// The Custom rules lobby's Custom Map button opened the Content Browser to choose the match's map.
    coop_custom_pick:bool,
    /// The single-player Custom match being set up (the maps screen's Custom Match button): its
    /// rules, mods and map; whether the rules editor should open now; and the match waiting on the
    /// overwrite popup.
    solo_custom:Option<SoloCustom>,
    solo_open:bool,
    solo_pending:Option<crate::community_index::Planned>,
    /// A custom map document being fetched for the lobby's map (its code), and one that failed.
    custom_dl:Option<(String,std::sync::mpsc::Receiver<Result<serde_json::Value,String>>)>,custom_dl_failed:Option<String>,
    /// How the Mods page opens: 0 the Mod Manager, 1 the Content Browser, 2 the Creator Hub.
    pub(crate) mods_entry:u8,
    /// Where Back from the Mods page returns after the foreground's Mod Manager button opened it
    /// (map / difficulty / mode select); None: the home screen.
    mods_from:Option<Screen>,
    /// A room link's code to join (links.rs), from any menu; and links opened while the game runs.
    pub pending_join:Option<String>,pub link_inbox:Option<std::sync::mpsc::Receiver<String>>,
    /// Create Match was pressed: the room opens on the lobby's first frame (create_coop_room).
    coop_create:bool,
    /// A profile opened from the co-op lobby (None: this player's own): shown on the next frame,
    /// and Back returns to the lobby.
    lobby_profile:Option<Option<serde_json::Value>>,from_lobby:bool,drop_profile:bool,
    /// The lobby's Rewards (GetVictoryLoot: the Monkey Money a co-op win pays) for its map,
    /// difficulty and mode.
    lobby_reward:Option<((String,u8,u8),Option<u64>)>,
    mod_ui_dirty:bool,custom_modes:Vec<String>,custom_mode:usize,
    settings: Option<Node>,
    /// Where the settings screen goes back to.
    settings_from: Screen,
    game_options_root: Option<Screen>,
    back_requested: bool,
    fore: Option<Node>,
    /// Maps that are exported (local_extracted/maps/<key>), in the game's order.
    list: Vec<(MapEntry, String)>,
    tier: usize,
    page: usize,
    map: usize,
    map_wheel: f32,
    map_wheel_t: f64,
    coop_setup:bool,
    /// Rejoin Co-op was asked for and hasn't got back in (or failed) yet.
    pub rejoining:bool,
    net:coop_session::Session,
    difficulty: usize,
    /// The MainMenuWorld island (models/mainmenu), loaded with the menu.
    world: Option<crate::render3d::Model>,
    world_tried: bool,
    world_motion: home_world::HomeMotion,
    root: PathBuf,
    /// Settings slider values (music, effects, voice, cursor size) and the one being dragged.
    pub sliders: [f32; 4],
    drag: Option<usize>,
    advanced: Option<Node>,
    pub adv: crate::advanced::Advanced,
    adv_scroll: f32,
    /// Advanced Options' selected section (kept while the game runs).
    adv_section: usize,
    /// The dropdown row (of `adv.rows()`) whose list is open.
    adv_dropdown: Option<usize>,
    hotkeys: Option<Node>,
    /// LanguageSelectUI with its buttons (language_screen).
    language: Option<Node>,
    /// ExtraSettingsUI and its rows' scroll.
    extras: Option<Node>,
    extras_scroll: f32,
    hotkeys_runtime: serde_json::Value,
    hotkey_msg: Option<f64>,
    pub binds: crate::keybinds::Keybinds,
    /// The hotkey row waiting for a key press.
    rebinding: Option<String>,
    hk_scroll: f32,
    /// Advanced Hotkeys expanded.
    hk_advanced: bool,
    /// The cursor slider's slide area, to mark the default size on.
    cursor_tick: Option<Rect>,
}

/// Scene dumps wrap the Canvas, whose RectTransform the Canvas component sizes to the screen.
/// LanguageSelectScreen's grid of buttons.
const LANG_BUTTONS: &str = "Canvas/LanguageSelectScreen/LanguageButtons";

/// LanguageSelectScreen.Open: a buttonPrefab per languageAsset entry, in its order, in the
/// container; LanguageSelectButton.Init: TextImage the language's name sprite, the active one's
/// button selectedSprite (GreenBtnLong) with its SelectedImage, the others deselectedSprite.
fn language_screen(m: &mut Node, button: &Path) {
    let Some(template) = Node::load(button) else { return };
    let active = crate::lang::active().id;
    let buttons: Vec<Node> = crate::lang::LANGUAGES.iter().map(|l| {
        let mut b = template.clone();
        b.name = l.name.to_string();
        b.active = true;
        b.set_sprite("TextImage", Some(l.sprite));
        b.set_active("SelectedImage", l.id == active);
        if let Some(img) = b.img.as_mut() {
            img.sprite = Some(if l.id == active { "GreenBtnLong" } else { "BlueBtnLong" }.into());
        }
        b
    }).collect();
    if let Some(c) = m.find_mut(LANG_BUTTONS) {
        c.children = buttons;
    }
}

fn scene(path: &Path) -> Option<Node> {
    let mut node=scene_node(Node::load(path)?);
    if let (Some(root),Some(page))=(path.parent().and_then(|p|p.parent()).and_then(|p|p.parent()),path.file_stem().and_then(|s|s.to_str())){
        crate::modding::menu_edits(root,page,&mut node);
    }
    Some(node)
}
fn scene_node(mut n: Node) -> Node {
    for c in &mut n.children {
        c.rt = Rt::default();
    }
    n.hide_named(&["Jewel", "JewelIcon", "ToggleJewel"]);
    n
}

/// The lobby's hero slot for a hero the room's rules leave out (OdysseyNoHeroIcon).
const BLOCKED_HERO_ICON:&str="OdysseyNoHeroIcon";
/// CoopPlayerPanel: each player's hero (or none), rank, banner and info button, from the
/// profile they sent (PlayerProfile). Returns the info popup to show when one was clicked.
/// (Its own function: inlined, the front end's draw grows past LLVM's stack.)
#[inline(never)]
/// The lobby's player panels; the slot whose info button was clicked.
fn bind_lobby_players(m:&mut Node,net:&coop_session::Session,hero_data:&serde_json::Value,hero_skins:&std::collections::HashMap<String,String>,
    modal:bool)->Option<u8>{
    let room=net.room.as_ref()?;
    let mut popup=None;
    for player in &room.players{
        let path=format!("Canvas/CoopLobbyScreen/CoopPlayerInfo/PlayerSlot{}/OccupiedState",player.slot+1);
        let pr=&player.profile;
        let none=std::collections::HashMap::new();
        let skins=if net.slot==Some(player.slot){hero_skins}else{&none};
        let icon=(!pr.hero.is_empty()).then(||selected_skin(hero_data,skins,&pr.hero)["icon"].as_str()).flatten().map(|s|s.strip_suffix(".png").unwrap_or(s).to_owned());
        // A hero the room's Custom rules leave out: the no-hero mark (ours, the owner's choice;
        // Room::hero_blocked, alike on every peer). Their hero stays picked; it can't be placed.
        let icon=if room.hero_blocked(player.slot){Some(BLOCKED_HERO_ICON.to_owned())}else{icon};
        m.set_active(&format!("{path}/HeroIcon"),icon.is_some());
        m.set_sprite(&format!("{path}/HeroIcon"),icon.as_deref());
        m.set_active(&format!("{path}/NoHeroIcon"),icon.is_none());
        // CoopPlayerPanel.SetSlotOccupied: rank on regularRankSpr (LvlHolder; no veteran rank here),
        // and the best co-op medal with its count (CoopDifficuiltyMedalPanel.Initialise).
        m.set_active(&format!("{path}/LvlStar"),true);
        m.set_sprite(&format!("{path}/LvlStar"),Some("LvlHolder"));
        m.set_text(&format!("{path}/LvlStar/LvlTxt"),&pr.level.to_string());
        const MEDALS:[&str;6]=["MedalCoopBronze","MedalCoopSilver","MedalCoopGold","MedalCoopImpoppable","MedalCoopImpoppableRuby","MedalCoopImpoppableHematite"];
        m.set_active(&format!("{path}/Difficulty"),true);
        m.set_sprite(&format!("{path}/Difficulty"),Some(MEDALS[(pr.medal as usize).min(5)]));
        m.set_text(&format!("{path}/Difficulty/BestRound"),&pr.medals.to_string());
        // (Another player's custom picture shows the default banner with Advanced > Show Other Players' Custom Pictures off.)
        let banner=crate::custom_picture::shown(&pr.banner,net.slot==Some(player.slot),crate::custom_picture::Kind::Banner);
        m.set_active(&format!("{path}/CustomBanner"),!banner.is_empty());
        m.set_sprite(&format!("{path}/CustomBanner/Image"),Some(banner).filter(|b|!b.is_empty()));
        m.set_active(&format!("{path}/InfoButton"),true);
        // (CoopLobbyScreen.PlayerInfoClicked: the player's profile, PlayerStatsUI.)
        if !modal&&m.clicked(&format!("{path}/InfoButton")){popup=Some(player.slot);}
    }
    popup
}

fn selected_skin<'a>(data: &'a serde_json::Value, selected: &std::collections::HashMap<String,String>, hero: &str) -> &'a serde_json::Value {
    let base = &data[hero];
    selected.get(hero).and_then(|id| base["skins"].as_array()?.iter().find(|s| s["id"].as_str() == Some(id)))
        .unwrap_or(base)
}

fn hero_collection_total(data: &serde_json::Value) -> usize {
    data.as_object().into_iter().flat_map(|heroes|heroes.values())
        .flat_map(|hero|hero["skins"].as_array().into_iter().flatten())
        .filter(|skin|skin["collection_counted"].as_bool().unwrap_or(true)).count()
}

pub(crate) struct HeroPattern { texture: Texture2D, material: Material }
impl HeroPattern {
    async fn load(root: &Path) -> Option<Self> {
        Self::load_image(root, "PowersPatternGreyBg.png").await
    }
    async fn load_image(root: &Path, name: &str) -> Option<Self> {
        Self::from_file(root, name)
    }
    /// A MenuBackgrounds texture (ui/hero_skins) with the VignetteUI tiling material.
    pub(crate) fn from_file(root: &Path, name: &str) -> Option<Self> {
        let texture = Texture2D::from_file_with_format(&std::fs::read(root.join("ui/hero_skins").join(name)).ok()?, None);
        texture.set_filter(FilterMode::Linear);
        unsafe { get_internal_gl().quad_context.texture_set_wrap(texture.raw_miniquad_id(),
            macroquad::miniquad::TextureWrap::Repeat, macroquad::miniquad::TextureWrap::Repeat); }
        let material = load_material(ShaderSource::Glsl {
            vertex: r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 Model;
uniform mat4 Projection;
varying vec2 uv;
varying vec4 color;
void main() { gl_Position=Projection*Model*vec4(position,1.0); uv=texcoord; color=color0/255.0; }
"#,
            fragment: r#"#version 100
precision highp float;
varying vec2 uv;
varying vec4 color;
uniform sampler2D Texture;
uniform vec4 Parameters;
void main() {
    float vignette=clamp(1.0-pow(length(uv*2.0-1.0),Parameters.z)*Parameters.w,0.0,1.0);
    vec4 sampleColor=texture2D(Texture,uv*Parameters.xy);
    sampleColor.rgb*=vignette;
    gl_FragColor=sampleColor*color;
}
"# }, MaterialParams { uniforms: vec![macroquad::miniquad::UniformDesc::new("Parameters",macroquad::miniquad::UniformType::Float4)], ..Default::default() }).ok()?;
        Some(Self {texture,material})
    }
    fn draw(&self, tint: Color) {
        // MenuBackgrounds.HeroDetailsUI: 15 tiles per height, vignette multiplier .7;
        // VignetteUI material: _Pow=1. Native callback sets X scale to tiles*width/height.
        self.draw_config(tint, 15.0, 0.7);
    }
    pub(crate) fn draw_config(&self, tint: Color, tiles: f32, vignette: f32) {
        self.material.set_uniform("Parameters", if tiles > 0.0 {
            [tiles*screen_width()/screen_height(), tiles, 1.0, vignette.max(0.0)]
        } else { [1.0, 1.0, 1.0, 0.0] });
        gl_use_material(&self.material);
        draw_texture_ex(&self.texture,0.0,0.0,tint,DrawTextureParams {dest_size:Some(vec2(screen_width(),screen_height())),..Default::default()});
        gl_use_default_material();
    }
}

/// Settled Animator state decoded from the original streamed/dense/constant curves.
/// Missing paths remain visible in the export for investigation; no guessed coordinates.
fn apply_pose(root: &mut Node, file: &Path, controller: &str, clip: &str) {
    let Some(data) = std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) else { return };
    apply_animation(root, &data, controller, clip, None);
}

pub(crate) fn curve_value(keys: &serde_json::Value, time: f32) -> Option<f32> {
    let key = keys.as_array()?.iter().rev().find(|k| k[0].as_f64().is_some_and(|t| t <= time as f64))?;
    let dt = time - key[0].as_f64()? as f32;
    let a = key[1].as_f64()? as f32;
    let b = key[2].as_f64()? as f32;
    let c = key[3].as_f64()? as f32;
    let d = key[4].as_f64()? as f32;
    Some(((a * dt + b) * dt + c) * dt + d)
}

/// Evaluate Unity's original streamed polynomials / dense linear samples at clip time.
pub(crate) fn apply_animation(root: &mut Node, data: &serde_json::Value, controller: &str, clip: &str, elapsed: Option<f32>) -> bool {
    let mut complete = true;
    for animator in data["animators"].as_array().into_iter().flatten() {
        if animator["controller"].as_str() != Some(controller) { continue; }
        for state in animator["clips"].as_array().into_iter().flatten() {
            if state["name"].as_str() != Some(clip) { continue; }
            let start = state["start"].as_f64().unwrap_or(0.0) as f32;
            let stop = state["stop"].as_f64().unwrap_or(0.0) as f32;
            let time = elapsed.map(|t| start + t).unwrap_or(stop).min(stop);
            complete &= time >= stop;
            for binding in state["bindings"].as_array().into_iter().flatten() {
                let Some(path) = binding["path"].as_str() else { continue };
                let Some(n) = root.find_mut(path) else { continue };
                let end = &binding["end"];
                let component = |i: usize| {
                    elapsed.and_then(|_| curve_value(&binding["curves"][i], time))
                        .or_else(|| {
                            let fallback = if elapsed.is_some() { &binding["start"] } else { end };
                            fallback[i].as_f64().map(|v|v as f32)
                        })
                };
                // Stripped/empty channels do not write a zero into the previous pose.
                // In LoadingUI's idle clip that would make the black background transparent.
                let Some(value) = component(0) else { continue };
                match binding["property"].as_str() {
                    Some("m_AnchoredPosition.x") => n.rt.pos.x = value,
                    Some("m_AnchoredPosition.y") => n.rt.pos.y = value,
                    Some("m_SizeDelta.x") => n.rt.size.x = value,
                    Some("m_SizeDelta.y") => n.rt.size.y = value,
                    Some("m_IsActive") => n.active = value != 0.0,
                    Some("m_Alpha") => n.alpha = value,
                    // Older local runtime exports leave TMP's m_fontColor channels unnamed.
                    _ if binding["property"].as_str().is_some_and(|p| p.starts_with("m_fontColor."))
                        || (binding["type"].as_i64()==Some(114) && binding["attribute"].as_u64()==Some(4185109675)) => {
                        if let Some(text)=n.txt.as_mut() {
                            match binding["property"].as_str().and_then(|p|p.rsplit('.').next()) {
                                Some("r")=>text.color.r=value,Some("g")=>text.color.g=value,
                                Some("b")=>text.color.b=value,_=>text.color.a=value,
                            }
                        }
                    }
                    Some("m_Color.r" | "m_Color.g" | "m_Color.b" | "m_Color.a") => {
                        let component = binding["property"].as_str().unwrap().rsplit('.').next().unwrap();
                        for color in n.img.as_mut().map(|i| &mut i.color).into_iter().chain(n.txt.as_mut().map(|t| &mut t.color)) {
                            match component { "r" => color.r=value, "g" => color.g=value, "b" => color.b=value, _ => color.a=value }
                        }
                    }
                    _ if binding["type"].as_i64() == Some(4) && binding["attribute"].as_i64() == Some(4) => {
                        if let Some(value)=component(2) { n.rt.rot=value; }
                    }
                    _ if binding["type"].as_i64() == Some(4) && binding["attribute"].as_i64() == Some(3) => {
                        n.rt.scale = vec2(value, component(1).unwrap_or(n.rt.scale.y));
                    }
                    _ => {}
                }
            }
        }
    }
    complete
}

/// Settings' slider row (icon, slider, percent text), for reuse on other screens (icon hidden).
fn slider_row(dir: &Path) -> Option<Node> {
    let st = scene(&dir.join("SettingsUI.json"))?;
    let mut row = st.find(&format!("{SETTINGS}/Panel/MainPanel/MainSettings/SFX/CursorScale"))?.clone();
    row.rt = Rt::default();
    row.le_min = Vec2::splat(-1.0);
    row.img = None;
    row.set_active("Icon", false);
    row.set_active("JewelBar", false);
    Some(row)
}

/// A UnityEngine.UI.Slider at `path` being dragged: pressing on it claims `slot`; while held the
/// value follows the cursor across the handle slide area. Returns the new value while dragging.
fn drag_slider(m: &Node, path: &str, slot: usize, drag: &mut Option<usize>) -> Option<f32> {
    if m.clicked(path) {
        *drag = Some(slot);
    }
    if *drag != Some(slot) {
        return None;
    }
    let r = m.rect(&format!("{path}/Handle Slide Area"))?;
    Some(((mouse_position().0 - r.x) / r.w.max(1.0)).clamp(0.0, 1.0))
}

/// Cursor size slider: 0..=1 -> 32..=128 px; the game's Normal cursor is 64 px (Assets.Cursor
/// hardware HandCursor 64x64; Large 96, X-Large 128).
pub const CURSOR_PX: (f32, f32, f32) = (32.0, 128.0, 64.0);

fn m_click(n: Option<&Node>, path: &str) -> bool {
    n.is_some_and(|n| n.clicked(path))
}

/// Directory key of a map id ("Tutorial" -> "tutorial", "#ouch" -> "-ouch").
pub fn map_key(id: &str) -> String {
    id.to_lowercase().replace('#', "-")
}

impl FrontEnd {
    /// RRBTD6_FRONT=modes_hard: the mode screen for Hard (screenshots).
    pub fn preview_hard_modes(&mut self) {
        self.difficulty = 2;
    }

    /// RRBTD6_FRONT=custommatch: the Custom Match screen with a default setup (screenshots).
    pub fn preview_custom_match(&mut self) {
        let map = self.list.first().map(|(_, k)| k.clone()).unwrap_or_default();
        self.solo_custom = Some(SoloCustom { rules: rrbtd6_coop::Challenge::default(), mods: Vec::new(), map });
        self.screen = Screen::Difficulty;
        // RRBTD6_CHALLENGE_EDITOR=1: straight into its rules editor (screenshots).
        if std::env::var_os("RRBTD6_CHALLENGE_EDITOR").is_some() { self.solo_open = true; }
    }
    /// A map save that can't be continued: the note, over the front end.
    /// A saved game made with another mod setup: the player picks (FrontAction::Continue's mods).
    pub fn saved_game_mod_choice(&mut self,map:String,body:&str,saved_available:bool){let root=self.root.clone();self.save_warning.open_mod_choice(&root,map,body,saved_available);}
    /// A saved game that can't be read (`key`: its slot): the player can start fresh there.
    pub fn saved_game_unreadable(&mut self,key:String,body:&str){let root=self.root.clone();self.save_warning.open_unreadable(&root,key,body);}
    pub fn saved_game_note(&mut self,body:&str){let root=self.root.clone();self.save_warning.open_note(&root,"Saved Game",body);}
    pub fn coop_poll(&mut self){self.net.poll();}
    pub fn coop_send(&mut self,command:rrbtd6_coop::Command){self.net.send(command);}
    pub fn coop_input(&mut self,action:rrbtd6_coop::Action){self.net.input(action);}
    pub fn coop_sequence(&self)->u64{self.net.sequence()}
    pub fn coop_frame(&mut self)->Option<rrbtd6_coop::Frame>{self.net.frames.pop_front()}
    pub fn coop_running(&self)->bool{self.net.running&&!self.net.error&&self.net.active()}
    pub fn coop_host(&self)->bool{self.net.host}
    /// In a co-op room (a client is connected), match or lobby.
    pub fn coop_in_room(&self)->bool{self.net.active()}
    pub fn coop_slot(&self)->u8{self.net.slot.unwrap_or(0)}
    pub fn coop_status(&self)->&str{&self.net.status}
    /// The co-op link's last measured round trip (ms), for the performance overlay.
    pub fn coop_ping(&self)->Option<u32>{self.net.latency}
    /// Rejoining after a dropped connection; another player is, and the match waits.
    pub fn coop_reconnecting(&self)->bool{self.net.reconnecting}
    /// Rejoining an already-running co-op match (Rejoin Co-op).
    pub fn coop_rejoining(&self)->bool{self.net.rejoining}
    /// Other players away (their connection dropped; the match goes on).
    pub fn coop_away(&self)->&[u8]{&self.net.away}
    /// Who hosts the match now.
    pub fn coop_host_slot(&self)->u8{self.net.host_slot}
    /// A co-op player's name (the room's).
    /// A co-op player's hero icon: their chosen skin's for this player, the hero's own for others.
    pub fn coop_hero_icon(&self,slot:u8,hero:&str)->Option<String>{
        let none=std::collections::HashMap::new();
        let skins=if self.net.slot==Some(slot){&self.hero_skins}else{&none};
        selected_skin(&self.hero_data,skins,hero)["icon"].as_str().map(|s|s.strip_suffix(".png").unwrap_or(s).to_owned())
    }
    pub fn coop_player_name(&self,slot:u8)->Option<String>{self.net.room.as_ref()?.players.iter().find(|p|p.slot==slot).map(|p|p.name.clone())}
    /// Frames received and not yet simulated (a rejoin's catch-up).
    pub fn coop_backlog(&self)->usize{self.net.frames.len()}
    /// Out of sync with the host: the frame it was found at, once (the game is then rebuilt as the
    /// match began and every frame so far, already queued, replayed).
    pub fn coop_take_resync(&mut self)->Option<u64>{self.net.take_resync()}
    /// The saved co-op rejoin ticket exists; forget it (its match is over).
    pub fn coop_forget_rejoin(root:&Path){coop_session::Session::forget_ticket(root)}
    /// Rejoin Co-op: back into the saved match.
    /// Create Match: the room opens at once on the last map picked (Monkey Meadow at first), as the
    /// game's PlaySocialScreen.OnCreateGameBtnDown -> Lobby.Create and CoopLobbyScreen.InitUI
    /// (InGameData's selected map); the map is changed from the lobby.
    /// The lobby map the host's settings carry: a community custom map the room has, else the picked one.
    fn coop_map_id(&self)->String{
        if let Some(r)=&self.net.room&& crate::custom_maps::code_of(&r.settings.map).is_some(){return r.settings.map.clone();}
        self.list.get(self.map).map(|(m,_)|m.id.clone()).unwrap_or_else(||"Tutorial".into())
    }
    /// The room's custom map (its code), fetched once when this machine lacks the document; true
    /// when it is in place (or the room's map isn't a custom one). A failed fetch isn't retried.
    fn coop_custom_ready(&mut self)->bool{
        let Some(code)=self.net.room.as_ref().and_then(|r|crate::custom_maps::code_of(&r.settings.map)) else{return true};
        if let Some((c,rx))=&self.custom_dl{
            match rx.try_recv(){
                Err(std::sync::mpsc::TryRecvError::Empty)=>return false,
                Ok(Err(_))|Err(_)=>{self.custom_dl_failed=Some(c.clone());self.custom_dl=None;}
                Ok(Ok(_))=>{self.custom_dl=None;}
            }
        }
        if crate::custom_maps::folder(&self.root).join(format!("{code}.json")).exists(){return true;}
        if self.custom_dl_failed.as_deref()!=Some(code.as_str()){
            let (tx,rx)=std::sync::mpsc::channel();let (root,c)=(self.root.clone(),code.clone());
            std::thread::spawn(move||{let _=tx.send(crate::custom_maps::download(&root,&c));});
            self.custom_dl=Some((code,rx));
        }
        false
    }
    pub fn create_coop_room(&mut self){
        let map=self.list.get(self.map).map(|(m,_)|m.id.clone()).unwrap_or_else(||"Tutorial".into());
        let settings=self.pages.get(&MenuPage::CoopLobby).map(|p|p.coop_settings(map.clone())).unwrap_or(rrbtd6_coop::Settings{map,..Default::default()});
        let root=self.root.clone();
        self.coop_setup=true;self.net.host_or_update(&root,settings);
    }
    /// Out of the co-op match, keeping it rejoinable (coop_session::Session::suspend).
    pub fn coop_suspend(&mut self){self.net.suspend();}
    pub fn coop_rejoin(&mut self)->bool{let root=self.root.clone();self.net.rejoin(&root)}
    pub fn coop_failed(&self)->bool{self.net.error||!self.net.active()}
    pub fn coop_stop(&mut self){self.net.leave();}
    /// The map list: the game's maps with a map.json, then enabled mods' maps.
    fn map_list(root: &Path) -> Vec<(MapEntry, String)> {
        let list: Vec<MapEntry> = std::fs::read_to_string(root.join("ui").join("mapset.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let mut list: Vec<_> = list
            .into_iter()
            .map(|m| {
                let k = map_key(&m.id);
                (m, k)
            })
            .filter(|(_, k)| root.join("maps").join(k).join("map.json").exists())
            .collect();
        list.extend(crate::mod_maps::catalog(root).into_iter().map(|(id, d)| (MapEntry { id: id.clone(), difficulty: d.difficulty, sprite: None }, id)));
        list
    }
    /// Mods were enabled or disabled: their maps join or leave the list.
    pub fn refresh_maps(&mut self, root: &Path) {
        self.list = Self::map_list(root);
        self.map = self.map.min(self.list.len().saturating_sub(1));
    }
    pub fn new(root: &Path) -> Self {
        let list = Self::map_list(root);
        // (ModRegistry's start: looks for newer versions of downloaded mods; mod_updates.rs.)
        crate::mod_updates::start(root);
        Self {
            account_generation:0,motion_screen:None,motion_began:None,motion_pending:false,motion_snap:false,screen_motions:Vec::new(),
            dir: root.join("ui").join("prefabs"),
            screen: Screen::Main,
            main: None,
            loading: None,
            main_runtime: std::fs::read_to_string(root.join("ui/runtime/MainMenuUi.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            main_open_animation: None,
            home_buttons:None,
            pages: std::collections::HashMap::new(),
            knowledge_category: 0,
            knowledge_page: (0.0,0.0,1.0),
            heroes_ui: None,
            backdrop: None,
            catalog: None,
            monkeys: None,
            // RRBTD6_MONKEY_SET=0..3: the Monkeys screen opens on that set (screenshots).
            monkey_set: std::env::var("RRBTD6_MONKEY_SET").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) % 4,
            heroes: std::fs::read_to_string(root.join("ui/runtime/hero_shop.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default(),
            hero_index: 0,
            hero_from: Screen::Main,
            hero_scrolls: [ScrollState::default(); 3],
            hero_drag: None,
            hero_levels_expanded: false,
            hero_level: 1,
            hero_runtime: std::fs::read_to_string(root.join("ui/runtime/HeroDetailsUI.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            hero_panel_animation: None,
            hero_open_animation: None,
            hero_swap_animation: None,
            hero_select_fx: None,
            hero_bg: None,
            hero_skins: std::fs::read_to_string(root.join("settings.json")).ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| serde_json::from_value(v["hero_skins"].clone()).ok()).unwrap_or_default(),
            skin_template: None,
            skin_owner: None,
            hero_pattern: None,
            menu_backgrounds: std::fs::read_to_string(root.join("ui/runtime/menu_backgrounds.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            menu_patterns: std::collections::HashMap::new(),
            hero_materials: std::fs::read_to_string(root.join("ui/runtime/hero_materials.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            hero_level_data: std::fs::read_to_string(root.join("ui/runtime/hero_levels.json")).ok()
                .and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default(),
            hero_data: std::fs::read_to_string(root.join("ui/runtime/hero_data.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            selected_hero: std::fs::read_to_string(root.join("settings.json")).ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| v["hero"].as_str().map(str::to_owned)),
            maps: None,
            map_pip: crate::welcome_popup::Carousel::load(&root.join("ui/prefabs")).pips.children.into_iter().next()
                .unwrap_or_else(|| crate::welcome_popup::Carousel::built().pips.children.into_iter().next().unwrap()),
            map_animators: std::fs::read_to_string(root.join("ui/runtime/MapSelectUI.json")).ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .map(|d| d["animators"].as_array().into_iter().flatten().filter_map(|a| Some((a["path"].as_str()?.to_owned(),
                    serde_json::json!({"animators":[a]})))).collect()).unwrap_or_default(),
            diff: None,
            save_warning:Default::default(),
            modes: None,
            mods_room:false,custom_map:None,coop_custom_pick:false,solo_custom:None,solo_open:false,solo_pending:None,custom_dl:None,custom_dl_failed:None,mods_entry:0,mods_from:None,pending_join:None,link_inbox:None,coop_create:false,lobby_profile:None,from_lobby:false,drop_profile:false,lobby_reward:None,mod_ui_dirty:false,custom_modes:Vec::new(),custom_mode:0,
            settings: None,
            settings_from: Screen::Main,
            game_options_root: None,
            back_requested: false,
            fore: None,
            list,
            tier: 0,
            page: 0,
            map: 0,
            map_wheel: 0.0,
            map_wheel_t: 0.0,
            coop_setup:std::env::var_os("RRBTD6_COOP_SETUP").is_some(),rejoining:false,
            net:Default::default(),
            difficulty: 1,
            world: None,
            world_tried: false,
            world_motion: home_world::HomeMotion::default(),
            root: root.to_path_buf(),
            sliders: [1.0, 1.0, 1.0, 0.5],
            drag: None,
            advanced: None,
            adv: crate::advanced::Advanced::default(),
            adv_scroll: 0.0,
            adv_section: 0,
            adv_dropdown: None,
            hotkeys: None,
            language: None,
            extras: None,
            extras_scroll: 0.0,
            hotkeys_runtime: std::fs::read_to_string(root.join("ui/runtime/HotkeysUI.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            hotkey_msg: None,
            binds: crate::keybinds::Keybinds::defaults(),
            rebinding: None,
            hk_scroll: 0.0,
            hk_advanced: false,
            cursor_tick: None,
        }
    }

    /// Loads a screen's scene the first time it's shown (the map select dump is 4 MB).
    fn ensure(&mut self) {
        let d = self.dir.clone();
        match self.screen {
            Screen::Main if self.main.is_none() => {
                self.main = scene(&d.join("MainMenuUI.json"));
                self.main_open_animation = Some(get_time());
                if let Some(m) = self.main.as_mut() {
                    apply_pose(m, &self.root.join("ui/runtime/MainMenuUi.json"), "HomeScreen", "Open");
                    mod_browser::add_home_button(m,&mut self.main_runtime);
                    m.set_active(&format!("{MAIN}/Mods"),self.adv.show_mods);
                    for n in ["EventButtonGroup", "LoadGame", "TopGroup/SocialSeasonsGoalPanel",
                        "BottomButtonGroup/CoOp/CoopAnim/Button/SocialBtnPip"] {
                        m.set_active(&format!("{MAIN}/{n}"), false);
                    }
                    m.hide_named(&["NewRibbon", "NewIcon", "NewTowerDot", "Pip", "LimitedTime", "ParagonAvailable", "SaleBanner",
                        "CoopButtonUnlockEffect", "HeroButtonUnlockEffect", "LockMessage", "Featured", "Updated", "Sale", "Flag", "MrBeast"]);
                }
            }
            Screen::Menu(page) if !self.pages.contains_key(&page) => {
                if let Some(mut node) = page.load(&self.dir, &self.root) { if page==MenuPage::Mods{node.set_mods_entry(self.mods_entry);} self.pages.insert(page, node); }
            }
            Screen::Monkeys if self.monkeys.is_none() => {
                self.monkeys = scene(&d.join("MonkeySelectUI.json"));
                if let Some(m) = self.monkeys.as_mut() {
                    m.hide_named(&["SeenCount", "Locked", "Giftbox", "GiftboxFillbar", "Quest",
                        "QuestLevelUnlock", "GiftboxUnlock", "NewTowerDot", "ParagonAvailable"]);
                    apply_pose(m, &self.root.join("ui/runtime/MonkeySelectUI.json"), "MonkeySelectAnimation", "Open");
                    apply_pose(m, &self.root.join("ui/runtime/MonkeySelectUI.json"), "MonkeyGroupAnimation", "Open");
                }
            }
            Screen::Heroes if self.heroes_ui.is_none() => {
                self.heroes_ui = scene(&d.join("HeroDetailsUI.json"));
                self.hero_open_animation = Some(get_time());
                if self.selected_hero.is_none() { self.selected_hero = self.heroes.first().map(|h| h.id.clone()); }
                self.hero_index = self.heroes.iter().position(|h| Some(&h.id) == self.selected_hero.as_ref()).unwrap_or(0);
                // Reproducible skin captures without changing the user's saved selection.
                if let Some((hero,skin)) = std::env::var("RRBTD6_HERO_PREVIEW").ok()
                    .and_then(|v| v.split_once(':').map(|(a,b)|(a.to_string(),b.to_string())))
                    && let Some(index) = self.heroes.iter().position(|h| h.id == hero) {
                        self.hero_index = index;
                        self.hero_skins.insert(hero,skin);
                    }
                if let Some(m) = self.heroes_ui.as_mut() {
                    for n in ["RogueLoadout", "DescriptionPopup", "RightSideGroup/BuyHeroStoreBundle",
                        "UpgradeDescriptions/UpgradesScrollExpand/Viewport/Upgrades/DescriptionPanel",
                        "HeroDetail/HeroPortraitDouble", "HeroDetail/BuyHeroStoreBundleLarge",
                        "HeroSelectCosts/Hero Requirements", "HeroSelectCosts/Buy Hero Requirements", "HeroSelectCosts/Quest",
                        "LeftSideGroup/VerticalGroup/Fade",
                        "LeftSideGroup/VerticalGroup/HeroSelectButtons/Scrollbar"] {
                        m.set_active(&format!("{HERO}/{n}"), false);
                    }
                    self.hero_level = std::env::var("RRBTD6_HERO_LEVEL").ok().and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1,20);
                    self.hero_levels_expanded = std::env::var_os("RRBTD6_HERO_EXPANDED").is_some();
                    apply_animation(m, &self.hero_runtime, "UpgradesList",
                        if self.hero_levels_expanded { "UpgradesListExpanded" } else { "UpgradesListMini" }, None);
                    m.hide_named(&["SelectFx", "ImageName", "PipNotification", "HeroButtonUnlockEffect",
                        "Lock", "StoreIcon", "Buy", "SaleBanner", "OrigDescription"]);
                    self.skin_template = m.find(&format!("{SKIN_GRID}/SkinBtn")).cloned();
                    if let Some(grid) = m.find_mut(HERO_GRID)
                        && let Some(template) = grid.children.first().cloned() {
                            grid.children = self.heroes.iter().enumerate().map(|(i,h)| {
                                let mut n = template.clone();
                                n.name = format!("Hero{i}");
                                n.set_sprite("Hero", h.icon.as_deref());
                                if let Some(img) = n.find_mut("Hero").and_then(|n| n.img.as_mut()) { img.preserve = true; }
                                n
                            }).collect();
                        }

                }
            }
            Screen::Maps if self.maps.is_none() => {
                self.maps = scene(&d.join(if self.coop_setup{"CoopMapSelectPrepared.json"}else{"MapSelectUI.json"}));
                if let Some(m) = self.maps.as_mut() {
                    for n in ["SearchBtnObject", "DifficultyLockFillbar", "EditorMaps"] {
                        m.set_active(&format!("{MAPS}/{n}"), false);
                    }
                    // Per-map account state: medals, unlock locks, "new", saved games.
                    m.hide_named(&["NewRibbon", "NewMapDot", "NewMapGlow", "LockedState", "Continue", "EmptyMedalContainer",
                        "SilverSparkles", "BronzeSparkles", "ChimpsSparklesFxHematite", "ChimpsGlintsFxGold", "CoopPlayersInfo",
                        "Friend", "CollectionEventIcon", "GoldenBloon", "Easy", "Medium", "Hard", "MonkeyTeams", "Medals"]);
                }
            }
            Screen::Difficulty if self.diff.is_none() => {
                self.diff = scene(&d.join("DifficultySelectUI.json"));
                if let Some(m) = self.diff.as_mut() {
                    m.hide_named(&["DifficultyMilestoneRewards", "Medals"]);
                    // Friends are removed (DEVIATIONS.md).
                    for n in ["FriendsPanel", "FriendsButton", "ContinueSavedGame"] {
                        m.set_active(&format!("{DIFF}/{n}"), false);
                    }
                }
            }
            Screen::Modes if self.modes.is_none() => {
                self.modes = scene(&d.join("ModeSelectUI.json"));
                if let Some(m) = self.modes.as_mut() {
                    m.hide_named(&["Lock", "Stars", "MilestoneRewards", "ModsCrossOut"]);
                    m.set_text(&format!("{MODES}/HardModes/Clicks/LockedState/Mode"),"CHIMPS");
                    self.custom_modes=crate::modding::custom_mode_buttons(&self.root,m);self.custom_mode=0;
                }
            }
            Screen::Settings if self.settings.is_none() => {
                self.settings = scene(&d.join("SettingsUI.json"));
                if let Some(m) = self.settings.as_mut() {
                    // Account / platform parts.
                    for n in ["Panel/Buttons/LogoutButton", "Panel/Buttons/BackupButton/BackingDataInfo",
                        "Panel/Buttons/Notifications",
                        "ButtonsBottomRight", "UpdateButton", "FrontierGroup", "ScreenSizePanel"] {
                        m.set_active(&format!("{SETTINGS}/{n}"), false);
                    }
                    // (DEVIATIONS.md) No Ninja Kiwi copyright line: only the installed BTD6's version.
                    let version = crate::client_version(&self.root);
                    m.set_text(&format!("{SETTINGS}/CopyrightText"), &format!("Version {version}"));
                    m.hide_named(&["Ribbon"]);
                    // SettingsScreen sizes the panel at runtime (the scene's layout alone gives the
                    // slider column no width): the panel spans the Panel's width, sliders fill it.
                    for row in ["CursorSpeed", "CursorScale"] {
                        m.set_active(&format!("{SETTINGS}/Panel/MainPanel/MainSettings/SFX/{row}"), false);
                    }
                    if let Some(n) = m.find_mut(&format!("{SETTINGS}/Panel/MainPanel")) {
                        n.le_pref[0] = 2900.0;
                    }
                    for p in ["Panel/MainPanel/MainSettings", "Panel/MainPanel/MainSettings/SFX"] {
                        if let Some(n) = m.find_mut(&format!("{SETTINGS}/{p}")) {
                            n.le_flex[0] = 1.0;
                        }
                    }
                }
            }
            Screen::Advanced if self.advanced.is_none() => {
                // Preserve the original rows and their paths; the sections are a left list
                // (advanced_panes), each showing only its own rows.
                self.advanced = scene(&d.join("AccessibilitySettingsUI.json"));
                // Dropdown rows use the co-op lobby's TMP dropdown (CoopLobbyUI DiffDropdown).
                let mut dropdown=scene(&d.join("CoopLobbyUI.json"))
                    .and_then(|m|m.find("Canvas/CoopLobbyScreen/BgPanel/StandardMatchUI/DiffDropdown").cloned());
                // Its list (Template) is drawn from the end of the rows instead, over the rows
                // below it (an open TMP dropdown's own sorting canvas).
                let list=dropdown.as_mut().and_then(|dd|dd.children.iter().position(|c|c.name=="Template").map(|i|dd.children.remove(i)));
                if let Some(m) = self.advanced.as_mut() {
                    if let Some(v) = m.find_mut(ACC_VIEW) {
                        v.clip = true;
                    }
                    let rows = self.adv.rows();
                    if let Some(c) = m.find_mut(ACC_CONTENT) {
                        // ContentSizeFitter owns the height; do not also stretch it by the
                        // viewport height, which leaves a false scrollbar when collapsed.
                        c.rt.amin.y=1.0;c.rt.amax.y=1.0;c.fit=[0,0];
                        let tpl = |n: &str| c.children.iter().find(|r| r.name == n).cloned();
                        if let (Some(toggle), Some(slider)) = (tpl("CashSpent"), tpl("EffectsScale")) {
                        let mut extra = Vec::new();
                        for (i, row) in rows.iter().enumerate() {
                            // (advanced_uniform_rows lays every row out alike.)
                            let mut r = if matches!(row, crate::advanced::Row::Slider(..)) {
                                slider.clone()
                            } else if let (crate::advanced::Row::Dropdown(..), Some(dd)) = (row, dropdown.as_ref()) {
                                // A toggle row, the dropdown in the switch's place.
                                let mut r = toggle.clone();
                                for n in ["Bg", "BtnOn", "HitBox"] {
                                    r.set_active(&format!("ToggleGroup/Anim/{n}"), false);
                                }
                                if let Some(g) = r.find_mut("ToggleGroup") {
                                    let mut dd = dd.clone();
                                    dd.name = "Dropdown".into();
                                    dd.rt.amin = vec2(1.0, 0.5);
                                    dd.rt.amax = vec2(1.0, 0.5);
                                    dd.rt.pivot = vec2(1.0, 0.5);
                                    dd.rt.pos = vec2(-ADV_RIGHT, 0.0);
                                    dd.rt.size.x = ADV_DROPDOWN_W;
                                    g.children.push(dd);
                                }
                                r
                            } else {
                                toggle.clone()
                            };
                            r.name = format!("Ours{i}");
                            extra.push(r);
                        }
                        extra.sort_by_key(|row|advanced_row_section(&row.name,&rows));
                        let mut original=std::mem::take(&mut c.children);
                        // No Memory Optimization row (DEVIATIONS.md).
                        original.retain(|r|r.name!="ReleaseMemory");
                        c.children.extend(original);
                        c.children.extend(extra);
                        if let Some(mut list)=list.clone(){
                            // Placed under its dropdown each frame, out of the rows' layout.
                            list.name=ADV_LIST.into();list.ignore_layout=true;list.active=false;
                            list.rt.amin=vec2(0.0,1.0);list.rt.amax=vec2(0.0,1.0);list.rt.pivot=vec2(0.0,1.0);
                            c.children.push(list);
                        }
                        advanced_uniform_rows(c);
                        }
                    }
                    advanced_panes(m);
                    advanced_sections(m,0,&self.adv.rows());
                }
            }
            Screen::Extras if self.extras.is_none() => {
                // (ExtraSettingsUI's Viewport has no mask component: the Double Cash icon, 450 tall
                // on a 300 panel, overhangs the panel's top edge and must not be clipped there.)
                self.extras = scene(&d.join("ExtraSettingsUI.json"));
            }
            Screen::Language if self.language.is_none() => {
                self.language = scene(&d.join("LanguageSelectUI.json")).map(|mut m| {
                    language_screen(&mut m, &d.join("LanguageSelectButton.json"));
                    m
                });
            }
            Screen::Hotkeys if self.hotkeys.is_none() => {
                self.hotkeys = scene(&d.join("HotkeysUI.json"));
                // The cursor slider (Settings' CursorScale row) replaces the three cursor boxes.
                let slider = slider_row(&d);
                if let Some(m) = self.hotkeys.as_mut() {
                    m.set_active(&format!("{HOTKEYS}/RestoreBtn/AnimatedObject"), false);
                    if let Some(v) = m.find_mut(&format!("{HOTKEYS}/Scroll/Viewport")) {
                        v.clip = true;
                    }
                    let cursor = format!("{HK_CONTENT}/TopGroup/SandboxContent/Cursor/Bg ");
                    for n in ["NormalCursorToggle", "LargeSoftwareCursorToggle", "XLargeSoftwareCursorToggle"] {
                        m.set_active(&format!("{cursor}/{n}"), false);
                    }
                    m.set_active(&format!("{HK_CONTENT}/TopGroup/SandboxContent/Cursor/Subtext"), false);
                    if let (Some(bg), Some(mut row)) = (m.find_mut(&cursor), slider) {
                        // The row (icon, slider, percent) centred under the "Cursor" title.
                        row.name = "CursorSlider".into();
                        row.rt = Rt::default();
                        row.rt.amin = vec2(0.5, 1.0);
                        row.rt.amax = vec2(0.5, 1.0);
                        row.rt.pivot = vec2(0.5, 0.5);
                        row.rt.pos = vec2(0.0, -200.0);
                        row.rt.size = vec2(1150.0, 222.0);
                        row.le_min = Vec2::splat(-1.0);
                        row.img = None;
                        row.set_active("Icon", false);
                        row.set_active("JewelBar", false);
                        bg.children.push(row);
                    }
                    // One HotkeyItem per action, named by its action id.
                    let towers: Vec<String> = crate::keybinds::TOWER_DEFAULTS.iter().map(|(t, _)| format!("tower:{t}")).collect();
                    let ids = |rows: &[crate::keybinds::Row]| rows.iter().map(|r| r.0.to_string()).collect::<Vec<_>>();
                    let mut monkeys = towers;
                    monkeys.extend(ids(&crate::keybinds::MONKEYS_EXTRA));
                    let cols: [(&str, Vec<String>); 6] = [
                        ("TopGroup/MonkeyContent", monkeys),
                        ("TopGroup/GameplayContent", ids(&crate::keybinds::GAMEPLAY)),
                        ("TopGroup/SandboxContent", ids(&crate::keybinds::SANDBOX)),
                        ("AdvancedHotkeys/MonkeysAdvanced", Vec::new()),
                        ("AdvancedHotkeys/GameplayAdvanced", ids(&crate::keybinds::GAMEPLAY_ADVANCED)),
                        ("AdvancedHotkeys/SandboxAdvanced", ids(&crate::keybinds::SANDBOX_ADVANCED)),
                    ];
                    for (col, acts) in cols {
                        if let Some(c) = m.find_mut(&format!("{HK_CONTENT}/{col}")) {
                            let Some(tpl) = c.children.iter().find(|r| r.name == "HotkeyItem").cloned() else { continue };
                            // Keep the column's other children (the sandbox Cursor box) first.
                            c.children.retain(|r| r.name != "HotkeyItem");
                            for a in acts {
                                let mut r = tpl.clone();
                                r.name = a;
                                r.set_active("BgSelected", false);
                                c.children.push(r);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        if self.fore.is_none() {
            self.fore = scene(&d.join("CommonForeground.json"));
            if let Some(f) = self.fore.as_mut() {
                for n in FORE_HIDDEN {
                    f.set_active(&format!("{FORE}/{n}"), false);
                }
            }
        }
    }

    pub fn begin_loading(&mut self) {
        if self.loading.is_none() { self.loading = loading::LoadingScreen::load(&self.root); }
        if let Some(screen) = &mut self.loading { screen.begin(); }
    }

    pub fn loading_open_done(&self) -> bool { self.loading.as_ref().is_none_or(|s| s.open_done()) }
    pub fn finish_loading(&mut self) { if let Some(s) = &mut self.loading { s.finish(); } }
    pub fn loading_closing(&self) -> bool { self.loading.as_ref().is_some_and(|s| s.closing()) }

    pub fn draw_loading(&mut self, hud: &mut Hud) {
        if self.coop_in_room() { self.coop_poll(); }
        if self.loading.is_none() { self.loading = loading::LoadingScreen::load(&self.root); }
        if let Some(screen) = &mut self.loading { screen.draw(hud); }
    }

    pub fn open_game_options(&mut self,screen:Screen,backdrop:crate::menus::Backdrop) {
        self.game_options_root=Some(screen);self.screen=screen;self.back_requested=false;
        self.motion_screen=None;
        self.backdrop=Some((screen_width() as u32,screen_height() as u32,backdrop));
        self.drag=None;self.rebinding=None;
    }
    pub fn request_back(&mut self) {self.back_requested=true;}
    pub fn return_home(&mut self) {
        self.net.leave();
        self.game_options_root=None;self.backdrop=None;

        self.screen = Screen::Main;
        self.main_open_animation = Some(get_time());
        self.hero_drag = None;
    }

    fn tier_maps(&self) -> Vec<usize> {
        (0..self.list.len()).filter(|&i| self.list[i].0.difficulty == self.tier).collect()
    }

    pub(crate) async fn prepare_home(&mut self) {
        if !self.world_tried {
            self.world_tried = true;
            self.world = crate::render3d::Model::load(&self.root.join("models").join("mainmenu")).await;
            // Seasonal props that belong to a removed home feature (DEVIATIONS.md "Home island"):
            // Easter's nest sits under the daily chest, which this game doesn't have.
            if let Some(w) = &mut self.world {
                for path in ["MainMenuWorld/Seasonal/Easter/EasterDecor/EasterNest"] { w.hide_subtree(path); }
            }
        }
    }

    pub(crate) async fn prepare_home_entry(&mut self)->Vec<String>{
        self.ensure();
        self.prepare_home().await;
        if let Some(world)=self.world.as_mut(){
            while self.world_motion.preparing(){
                self.world_motion.update(&self.root,world);
                if self.world_motion.preparing(){next_frame().await;}
            }
        }
        fn visit(n:&Node,names:&mut Vec<String>){
            if !n.active{return;}
            if let Some(name)=n.img.as_ref().filter(|i|i.enabled).and_then(|i|i.key()){names.push(name.to_owned());}
            for child in &n.children{visit(child,names);}
        }
        let mut names=Vec::new();
        if let Some(node)=&self.main{visit(node,&mut names);}
        if let Some(node)=&self.fore{visit(node,&mut names);}
        names.sort();names.dedup();names
    }

    fn prepare_screen_motion(&mut self){
        if self.motion_screen==Some(self.screen){return;}
        let map_entrance=self.motion_screen.is_none() || self.motion_screen==Some(Screen::Main) || self.motion_screen==Some(Screen::Menu(MenuPage::Social));
        self.motion_screen=Some(self.screen);self.motion_began=None;self.motion_pending=true;
        if self.screen==Screen::Maps && !map_entrance{self.motion_pending=false;self.motion_snap=true;}
        
        if self.screen==Screen::Extras{self.extras_scroll=0.0;}
        if self.screen==Screen::Advanced {
            self.adv_scroll=0.0;self.drag=None;self.adv_dropdown=None;
            // Screenshot previews never change the saved settings.
            if std::env::var_os("RRBTD6_AUTOTEST").is_some(){
                if let Ok(groups)=std::env::var("RRBTD6_ADVANCED_SECTIONS")
                    && let Some(i)=ADV_LAYOUT.iter().position(|(name,_)|groups.split(',').any(|v|v.eq_ignore_ascii_case(name))){self.adv_section=i;}
                // RRBTD6_ADVANCED_DROPDOWN=<row> opens that dropdown row's list.
                self.adv_dropdown=std::env::var("RRBTD6_ADVANCED_DROPDOWN").ok().and_then(|v|v.parse().ok());
            }
        }
        if self.screen_motions.iter().any(|(s,..)|*s==self.screen){
            if let Some((_,_,buttons,..))=self.screen_motions.iter_mut().find(|(s,..)|*s==self.screen){buttons.reset();}return;
        }
        let spec=match self.screen{
            Screen::Maps=>("MapSelectUI","MapSelectScreen","Open"),
            Screen::Difficulty=>("DifficultySelectUI","DifficultySelectScreen","Open"),
            Screen::Modes=>("ModeSelectUI","ModeSelectScreen","Open"),
            Screen::Settings=>("SettingsUI","SettingsAnimation","Open"),
            Screen::Advanced=>("AccessibilitySettingsUI","PopupWithBgAnim","PopupWithBgOpen"),
            Screen::Hotkeys=>("HotkeysUI","HotKeysAnimation","Open"),
            Screen::Extras=>("ExtraSettingsUI","ExtraSettingsAnimation","ExtraSettingsOpen"),
            Screen::Language=>("LanguageSelectUI","LanguageSelectAnimation","Open"),
            Screen::Monkeys=>("MonkeySelectUI","MonkeySelectAnimation","Open"),
            _=>{self.motion_pending=false;return;}
        };
        if let Some(mut data)=std::fs::read(self.root.join(format!("ui/runtime/{}.json",spec.0))).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok()){
            let buttons=button_motion::ButtonMotion::from_runtime(&data);
            if let Some(animators)=data["animators"].as_array_mut(){animators.retain(|a|a["controller"]==spec.1 || (self.screen==Screen::Monkeys && a["controller"]=="MonkeyGroupAnimation") || (self.screen==Screen::Maps && a["controller"]=="MapGroup"));}
            self.screen_motions.push((self.screen,data,buttons,spec.1,spec.2));
        }
    }

    pub(crate) fn finish_startup(&mut self) {
        self.screen = Screen::Main;
        self.ensure();
        self.main_open_animation = Some(get_time());
    }

    pub(crate) async fn draw_home_underlay(&mut self) {
        self.draw_world_with_input(false).await;
    }

    /// Draws the island behind the menus (MainMenuWorld's camera: perspective, 21.7 / 28 degrees by aspect,
    /// at (0, -510, -726) pitched 19.2 degrees down).
    async fn draw_world(&mut self) {
        self.draw_world_with_input(true).await;
    }

    async fn draw_world_with_input(&mut self, allow_input: bool) {
        self.prepare_home().await;
        clear_background(Color::from_rgba(120, 196, 236, 255));
        let Some(w) = &mut self.world else { return };
        w.sync_decorations();
        self.world_motion.update(&self.root, w);
        let pitch = 2.0 * 0.166_949_42f32.asin();
        let pos = crate::render3d::gl(0.0, -510.0, -726.0);
        let fwd = crate::render3d::gl(0.0, -pitch.sin(), pitch.cos());
        let camera = |aspect: f32, render_target: Option<RenderTarget>| Camera3D {
            position: pos,
            target: pos + fwd,
            up: crate::render3d::gl(0.0, pitch.cos(), pitch.sin()),
            fovy: home_world::home_fov_degrees(aspect).to_radians(),
            aspect: Some(aspect),
            projection: Projection::Perspective,
            z_near: 100.0,
            z_far: 1300.0,
            render_target,
            ..Default::default()
        };
        // RRBTD6_WORLD_LAYERS=spec.json draws the island's `base` parts and animated models
        // (render3d::path_shown's prefixes; no particles) into _base.png, then once more per
        // layer with that layer's hidden ({name}.png), and exits: where the two differ is where
        // the layer shows (website/build_hero_silhouette.py). Spec: {"out", "width", "height",
        // "wait" (frames, default 240), "base": [prefix..], "layers": [{"name", "paths"}]}.
        if let Some(spec) = std::env::var("RRBTD6_WORLD_LAYERS").ok()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        {
            static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let wait = spec["wait"].as_u64().unwrap_or(240);
            if FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= wait {
                let strings = |v: &serde_json::Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_owned)).collect() };
                let out = PathBuf::from(spec["out"].as_str().unwrap_or("."));
                let (width, height) = (spec["width"].as_u64().unwrap_or(1920) as u32, spec["height"].as_u64().unwrap_or(1080) as u32);
                let target = render_target_ex(width, height, RenderTargetParams { sample_count: 1, depth: true });
                let base = strings(&spec["base"]);
                let mut renders = vec![("_base".to_owned(), base.clone())];
                for layer in spec["layers"].as_array().into_iter().flatten() {
                    let mut prefixes = base.clone();
                    prefixes.extend(strings(&layer["paths"]).into_iter().map(|p| format!("-{p}")));
                    renders.push((layer["name"].as_str().unwrap_or("layer").to_owned(), prefixes));
                }
                let time = get_time() as f32;
                for (name, prefixes) in renders {
                    let saved = w.isolate(&prefixes);
                    set_camera(&camera(width as f32 / height as f32, Some(target.clone())));
                    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
                    w.draw_with_time(time);
                    self.world_motion.draw_where(fwd, time, &|path| crate::render3d::path_shown(&prefixes, path), false);
                    set_default_camera();
                    w.restore_hidden(saved);
                    let file = out.join(format!("{name}.png"));
                    target.texture.get_texture_data().export_png(&file.to_string_lossy());
                    eprintln!("world layer: {}", file.display());
                }
                std::process::exit(0);
            }
        }
        set_camera(&camera(screen_width() / screen_height(), None));
        if self.screen==Screen::Main && allow_input {
            let vp=unsafe {get_internal_gl()}.quad_gl.get_projection_matrix();
            self.world_motion.debug_interact(vp,w);
            if is_mouse_button_pressed(MouseButton::Left) {
                fn over_button(node:&Node,p:Vec2)->bool {node.active && ((node.button && node.screen.contains(p)) || node.children.iter().any(|n|over_button(n,p)))}
                let pointer=mouse_position().into();
                if !self.main.as_ref().is_some_and(|n|over_button(n,pointer)){self.world_motion.interact(pointer,vp,w);}
            }
        }
        w.draw();
        self.world_motion.draw(fwd);
        set_default_camera();
    }
}

impl Hud {
    /// Draws the front end; returns a game to start (or quit).
    pub async fn draw_front(&mut self, fe: &mut FrontEnd) -> Option<FrontAction> {
        self.account_ui.poll();
        if fe.account_generation!=self.account_ui.generation {
            fe.account_generation=self.account_ui.generation;
            fe.main=None;fe.fore=None;fe.maps=None;fe.heroes_ui=None;fe.monkeys=None;fe.pages.clear();
        }
        if self.account_ui.is_open() {
            if let Some(bg)=&self.account_ui.backdrop{bg.draw();}else{clear_background(Color::from_rgba(30,80,110,255));}
            self.draw_account_ui();return None;
        }
        if fe.screen == Screen::Loading {
            fe.draw_loading(self);
            return None;
        }
        fe.net.poll();
        if let Some(setup)=fe.net.prepared.take(){return Some(FrontAction::Coop(setup));}
        // A profile opened from the co-op lobby: the profile page made afresh for it.
        if std::mem::take(&mut fe.drop_profile){fe.pages.remove(&MenuPage::Profile);}
        if let Some(other)=fe.lobby_profile.take(){
            account_preview::view_other(other);fe.pages.remove(&MenuPage::Profile);fe.from_lobby=true;
        }
        if fe.screen==Screen::Menu(MenuPage::CoopLobby){
            if std::mem::take(&mut fe.coop_create){fe.create_coop_room();}
            if let Some(room)=&fe.net.room&& let Some(index)=fe.list.iter().position(|(m,_)|m.id==room.settings.map){fe.map=index;}
            if !fe.net.active()&&!fe.net.error&&std::env::var_os("RRBTD6_COOP_HOST").is_some(){
                // (Local playtesting: RRBTD6_COOP_MAP=<map id> opens the room on that map.)
                let map=std::env::var("RRBTD6_COOP_MAP").ok().filter(|m|fe.list.iter().any(|(e,_)|&e.id==m))
                    .or_else(||fe.list.get(fe.map).map(|(m,_)|m.id.clone())).unwrap_or_else(||"Tutorial".into());
                fe.net.host_or_update(&fe.root,rrbtd6_coop::Settings{map,..Default::default()});
            }
            if !fe.net.active()&&!fe.net.error&& let Ok(code)=std::env::var("RRBTD6_COOP_JOIN"){fe.net.join(&fe.root,&code);}
        }
        let ui_phase=std::time::Instant::now();
        fe.ensure();
        if std::env::var_os("RRBTD6_TIMING").is_some()&&ui_phase.elapsed().as_millis()>5 {eprintln!("ui-phase: ensure {:.3} ms",ui_phase.elapsed().as_secs_f64()*1000.0);}
        let ui_background=std::time::Instant::now();
        fe.prepare_screen_motion();
        if fe.game_options_root.is_some() {
            clear_background(BLACK);
            if let Some((_,_,bg))=&fe.backdrop {bg.draw();}
        } else if fe.screen == Screen::Heroes {
            if fe.hero_pattern.is_none() {
                fe.hero_pattern = HeroPattern::load(&fe.root).await;
            }
            let tint = fe.heroes.get(fe.hero_index).map(|h| selected_skin(&fe.hero_data, &fe.hero_skins, &h.id))
                .and_then(|skin| crate::ui::color(&skin["color"])).unwrap_or(WHITE);
            if let Some(pattern) = &fe.hero_pattern { pattern.draw(tint); }
        } else if let Screen::Menu(page) = fe.screen {
            clear_background(BLACK);
            let config = &fe.menu_backgrounds[page.background_key()];
            if let Some(name) = config["image"].as_str() {
                if !fe.menu_patterns.contains_key(name)
                    && let Some(pattern) = HeroPattern::load_image(&fe.root, name).await {
                        fe.menu_patterns.insert(name.to_owned(),pattern);
                    }
                if let Some(pattern) = fe.menu_patterns.get(name) {
                    let tint = fe.pages.get(&page).and_then(|p| p.background_tint())
                        .or_else(|| crate::ui::color(&config["color"])).unwrap_or(WHITE);
                    pattern.draw_config(tint,
                        config["tiles"].as_f64().unwrap_or(-1.0) as f32,
                        config["vignette"].as_f64().unwrap_or(-1.0) as f32);
                }
            } else {
                let size = (screen_width() as u32, screen_height() as u32);
                if fe.backdrop.as_ref().is_none_or(|(w,h,_)| (*w,*h) != size) {
                    let world_phase=std::time::Instant::now();
                    fe.draw_world().await;
                    if std::env::var_os("RRBTD6_TIMING").is_some(){eprintln!("ui-phase: world {:.3} ms",world_phase.elapsed().as_secs_f64()*1000.0);}
                    let capture_phase=std::time::Instant::now();
                    fe.backdrop = Some((size.0,size.1,crate::menus::Backdrop::capture()));
                    if std::env::var_os("RRBTD6_TIMING").is_some(){eprintln!("ui-phase: capture {:.3} ms",capture_phase.elapsed().as_secs_f64()*1000.0);}
                }
                if let Some((_,_,bg)) = &fe.backdrop { bg.draw(); }
            }
        } else if fe.screen == Screen::Main {
            fe.draw_world().await;
            // Footage mode (main.rs menu_background_mode): the island only, no UI or popups.
            if crate::menu_background_mode() { return None; }
        } else {
            let size = (screen_width() as u32, screen_height() as u32);
            if fe.backdrop.as_ref().is_none_or(|(w,h,_)| (*w,*h) != size) {
                fe.draw_world().await;
                fe.backdrop = Some((size.0, size.1, crate::menus::Backdrop::capture()));
            }
            if let Some((_,_,bg)) = &fe.backdrop {
                let tint = (fe.screen == Screen::Heroes).then(|| fe.heroes.get(fe.hero_index))
                    .flatten().and_then(|h| fe.hero_data[&h.id]["color"].as_array());
                if let Some(c) = tint.filter(|c| c.len() == 4) {
                    bg.draw_tinted(Color::new(c[0].as_f64().unwrap_or(1.0) as f32, c[1].as_f64().unwrap_or(1.0) as f32,
                        c[2].as_f64().unwrap_or(1.0) as f32, c[3].as_f64().unwrap_or(1.0) as f32));
                } else { bg.draw(); }
            }
        }
        if matches!(fe.screen, Screen::Monkeys | Screen::Upgrades) {
            // The collection browser includes every tower, regardless of the last game's mode.
            if fe.catalog.is_none() {
                fe.catalog = std::fs::read_to_string(fe.root.join("game/game.json")).ok()
                    .and_then(|s| serde_json::from_str::<crate::data::GameData>(&s).ok())
                    .map(|mut data| { data.mode = "Medium".into(); Box::new(crate::game::Game::new(data)) });
                if let Some(g) = &fe.catalog {
                    self.menus.open_upgrades(g.shop.iter().position(|s| !s.hero).unwrap_or(0));
                }
            }
        }
        if fe.screen == Screen::Upgrades {
            if let Some(g) = &fe.catalog {
                // (Its Closed clip plays first: Menus::close_upgrades.)
                let asked = self.draw_menu(crate::menus::Menu::Upgrades, g, false).iter()
                    .any(|a| matches!(a, crate::menus::MenuAction::Close)) || is_key_pressed(KeyCode::Escape);
                if asked && self.menus.close_upgrades() {
                    fe.screen = Screen::Monkeys;
                }
            } else { fe.screen = Screen::Monkeys; }
            return None;
        }
        let loc = &self.menus.loc;
        let s = Hud::canvas_scale();
        let canvas = vec2(screen_width() / s, screen_height() / s);
        let full = R { min: Vec2::ZERO, size: canvas };
        let mut out = None;
        let mut next = fe.world_motion.take_action().and_then(|a|MenuPage::from_name(&a)).map(Screen::Menu);
        let mut browse = None;
        let options_can_close=fe.rebinding.is_none();
        // The support popup (see support_popup.rs) leaves the screen behind it inert.
        let social=fe.screen==Screen::Menu(MenuPage::Social);
        let can_rejoin=if social||fe.screen==Screen::Main{
            fe.net.can_rejoin(&fe.root,social)
        }else{fe.net.clear_offer();false};
        let support = self.support_open()
            || fe.save_warning.is_open()
            || self.welcome.is_open()
            || self.coop_mods.is_open()
            || self.rejoin.is_open()
            || self.menus.level_up.is_open()
            || self.challenge_editor.is_open()
            || self.mod_editor.is_open();
        crate::uitree::block_input(support);
        let back_button = fe.screen != Screen::Main && !support && fe.fore.as_ref().is_some_and(|f| f.clicked(&format!("{FORE}/Back/Back")));
        let back = fe.screen != Screen::Main && !support
            && (std::mem::take(&mut fe.back_requested) || is_key_pressed(KeyCode::Escape) || back_button);
        // The Back button is MenuManager.Back: its return2Sound. (Escape is ProcessEscape, silent.)
        if back_button {
            crate::ui_sound::play("MenuManager.return2Sound", 0.5, "MenuManager.Back");
        }
        // A room link (links.rs): into its lobby from any menu screen (not out of a match under
        // way, nor over a popup: after them).
        if let Some(inbox)=&fe.link_inbox{while let Ok(link)=inbox.try_recv(){if let Some(code)=crate::links::join_code(&link){fe.pending_join=Some(code);}}}
        if !support&&!fe.net.running
            && let Some(code)=fe.pending_join.take(){
                next=Some(Screen::Menu(if fe.net.join(&fe.root,&code){self.coop_mods.reset();MenuPage::CoopLobby}else{MenuPage::JoinMatch}));
            }
        match fe.screen {
            Screen::Main => {
                if let Some(m) = fe.main.as_mut() {
                    // Our main menu toggles (Advanced settings, see DEVIATIONS.md).
                    m.set_active(&format!("{MAIN}/Mods"),fe.adv.show_mods);
                    m.set_active(&format!("{MAIN}/PlayerInfo/Group/MailboxButton"),!fe.adv.hide_mailbox);
                    if m.clicked(&format!("{MAIN}/Mods/Button"))||m.clicked(&format!("{MAIN}/Mods/Button/Text")){fe.mods_room=false;fe.mods_entry=3;fe.mods_from=None;next=Some(Screen::Menu(MenuPage::Mods));}
                    // Removed menu entries leave the Trophy Store in the former Achievements slot.
                    // The Mailbox stays, empty for now: no new-mail glow or pip.
                    for path in ["BottomButtonGroup/Legends","Store","Achievements","PlayerInfo/Group/MailboxButton/NewGlow","PlayerInfo/Group/MailboxButton/NewPip",
                        "TopGroup/SocialSeasonsGoalPanel","BottomButtonGroup/CoOp/CoopAnim/Button/SocialBtnPip"] {m.set_active(&format!("{MAIN}/{path}"),false);}
                    let trophy_y = m.find(&format!("{MAIN}/Achievements")).map(|n| n.rt.pos.y);
                    if let (Some(trophy_y), Some(trophy)) = (trophy_y, m.find_mut(&format!("{MAIN}/TrophyStore"))) {trophy.rt.pos.y = trophy_y;}
                    if let Some(page)=home_events::update(&fe.root,m,s,&fe.adv.hidden_events()){next=Some(Screen::Menu(page));}
                    if let Some(hero)=fe.selected_hero.as_deref().or_else(||fe.heroes.first().map(|h|h.id.as_str())) {
                        let skin=selected_skin(&fe.hero_data,&fe.hero_skins,hero);
                        m.set_sprite(&format!("{MAIN}/BottomButtonGroup/Heroes/HeroesAnim/Button"),skin["icon"].as_str().and_then(|s|s.strip_suffix(".png")));
                    }
                    if let Some(began) = fe.main_open_animation
                        && apply_animation(m, &fe.main_runtime, "HomeScreen", "Open", Some((get_time()-began) as f32)) {
                            fe.main_open_animation = None;
                        }
                    fe.home_buttons.get_or_insert_with(||button_motion::ButtonMotion::from_runtime(&fe.main_runtime)).update(m);
                    if m.clicked(&format!("{MAIN}/BottomButtonGroup/Play/PlayAnim/Button")) {
                        fe.net.leave();fe.coop_setup=false;fe.maps=None;next = Some(Screen::Maps);
                    }
                    if m.clicked(&format!("{MAIN}/BottomButtonGroup/Heroes/HeroesAnim/Button")) {
                        fe.hero_from=Screen::Main;
                        next = Some(Screen::Heroes);
                    }
                    if m.clicked(&format!("{MAIN}/BottomButtonGroup/Monkeys/MonkeysAnim/Button")) {
                        next = Some(Screen::Monkeys);
                    }
                    if m.clicked(&format!("{MAIN}/Settings/Button")) {
                        fe.settings_from = Screen::Main;
                        next = Some(Screen::Settings);
                    }
                    for (path,page) in [
                        ("BottomButtonGroup/Knowledge/KnowledgeAnim/Button", MenuPage::Knowledge),
                        ("BottomButtonGroup/CoOp/CoopAnim/Button", MenuPage::Social),
                        ("BottomButtonGroup/Powers/PowersAnim/Button", MenuPage::Powers),
                        ("PlayerInfo/PlayerAvatar/Hit", MenuPage::Profile),
                        ("TrophyStore/Button", MenuPage::TrophyStore),
                        ("PlayerInfo/Group/MailboxButton", MenuPage::Mailbox),
                    ] {
                        if m.clicked(&format!("{MAIN}/{path}")) { next = Some(Screen::Menu(page)); }
                    }
                    if m.clicked(&format!("{MAIN}/ExitButton/Button")) || is_key_pressed(KeyCode::Escape) {
                        out = Some(FrontAction::Quit);
                    }
                }
            }
            Screen::Menu(page) => {
                let mut back=back;
                let (lobby_map,map_ready)=if page==MenuPage::CoopLobby{(fe.coop_map_id(),fe.coop_custom_ready())}else{(String::new(),true)};
                if let Some(menu) = fe.pages.get_mut(&page) {
                    if let Some(browser)=&mut menu.mods {
                        let room=if fe.mods_room{fe.net.room.as_ref().map(|r|(r.mods.as_slice(),fe.net.host))}else{None};
                        browser.bind_room(&mut menu.node,room);
                        if fe.mods_room&&fe.net.error{browser.report_error(&mut menu.node,fe.net.status.clone());}
                        // (The Mod Manager popup's OK and its dimmed background close it as Back does.)
                        if browser.take_close(){back=true;}
                        browser.sync_all_off(fe.adv.all_mods_off);
                        if let Some(off)=browser.take_all_mods(){fe.adv.all_mods_off=off;out=Some(FrontAction::Advanced(fe.adv.clone()));}
                    }
                    if let Some(ids)=menu.mods.as_mut().and_then(|m|m.pending.take()){
                        if fe.mods_room{fe.net.select_mods(&fe.root,ids);}
                        else{
                            out=Some(FrontAction::Mods(ids));
                            fe.main=None;fe.maps=None;fe.modes=None;fe.diff=None;fe.settings=None;fe.mod_ui_dirty=true;
                        }
                    }
                    else if let Some(settings)=menu.mods.as_mut().and_then(|m|m.pending_settings.take()){out=Some(FrontAction::ModSettings(settings));}
                    if let Some(change)=menu.jukebox.as_mut().and_then(|j|j.pending.take()){out=Some(FrontAction::Jukebox(change));}
                    if back && menu.dismiss_search() {back=false;}
                    menu.animate();
                    menu.update_scroll(ScrollInput { pointer:mouse_position().into(),pressed:!support&&is_mouse_button_pressed(MouseButton::Left),
                        held:!support&&is_mouse_button_down(MouseButton::Left),released:!support&&is_mouse_button_released(MouseButton::Left),
                        wheel:if support {0.0} else {crate::hud::wheel_notches()},dt:get_frame_time(),scale:s });
                    if std::mem::take(&mut menu.home_requested){fe.net.leave();next=Some(Screen::Main);}
                    // The Powers page's Insta Monkeys tab (browse only).
                    if page==MenuPage::Powers{
                        let insta_click = (!support && is_mouse_button_released(MouseButton::Left) && !menu.was_dragged()).then(|| mouse_position().into());
            if self.insta_collection.frame(&mut menu.node,&fe.root,&self.insta_towers,&mut self.sprites,&self.menus.loc,insta_click,back){back=false;}
            if self.insta_collection.take_scroll_reset() { menu.reset_scroll("Canvas/InstaTowerScreen/Selections/InstaMonkeyScene/"); }
                    }
                    if page==MenuPage::CoopLobby{
                        // A guest is asked about the room's mods first; Leave goes back to Co-op.
                        // (Mods on the reviewed list download without the question.)
                        if !fe.net.host&& let Some(room)=&fe.net.room{self.coop_mods.offer(&room.mods);}
                        if self.coop_mods.take_auto(){fe.net.fetch_mods();}
                        match self.coop_mods_choice.take(){
                            Some(crate::coop_mods_popup::Choice::Download)=>fe.net.fetch_mods(),
                            Some(crate::coop_mods_popup::Choice::Leave)=>{fe.net.leave();self.coop_mods.reset();next=Some(Screen::Menu(MenuPage::Social));},
                            None=>{},
                        }
                        // The Custom rules editor (the lobby's Mods button), its result back into
                        // the lobby. Its mods go to the room once they can (room_packages: a mod
                        // that can't be shared says why and the room's stay); before the room
                        // exists, they wait for it.
                        if let Some((rules,mods))=self.challenge_done.take(){
                            let sorted=|mut v:Vec<String>|{v.sort();v};
                            let current=sorted(fe.net.room.as_ref().map_or_else(||fe.net.queued_mods.clone(),|r|r.mods.iter().map(|m|m.id.clone()).collect()));
                            // (The match's own mod settings: the room's mods are rebuilt with them.)
                            let settings_changed=rules.mod_settings!=fe.net.match_mod_settings;
                            fe.net.match_mod_settings=rules.mod_settings.clone();
                            let mods=if mods==current&&!settings_changed{mods}else{match crate::modding::match_packages(&fe.root,&mods,&rules.mod_settings){
                                Ok(_)=>{if fe.net.active(){fe.net.select_mods(&fe.root,mods.clone());}else{fe.net.queued_mods=mods.clone();}mods},
                                Err(e)=>{self.welcome.show("",&e);current},
                            }};
                            menu.coop_set_rules(rules,mods);
                        }
                        if let Some((view,rules,difficulty,mode,picked))=menu.coop_edit_request(){
                            let towers=self.challenge_towers.clone();
                            let label=match fe.net.room.as_ref().and_then(|r|crate::custom_maps::code_of(&r.settings.map)){
                                Some(code)=>format!("Custom Map {code}"),
                                None=>fe.list.get(fe.map).map(|(e,_)|loc.get(&e.id).cloned().unwrap_or_else(||crate::spaced(&e.id))).unwrap_or_default(),
                            };
                            self.challenge_editor.set_map_label(&label);
                            let map_key=fe.net.room.as_ref().map(|r|r.settings.map.clone()).filter(|m|crate::custom_maps::code_of(m).is_some()).or_else(||fe.list.get(fe.map).map(|(_,k)|k.clone())).unwrap_or_default();
                            self.challenge_editor.set_map_key(&map_key);
                            self.challenge_editor.set_map_sprite(fe.list.iter().find(|(_,k)|*k==map_key).and_then(|(e,_)|e.sprite.as_deref()));
                            // The host picks from every mod it has; a guest sees the room's.
                            let room=view.then(||fe.net.room.as_ref().map_or(&[][..],|r|r.mods.as_slice()));
                            let mods=crate::challenge_editor::mod_entries(&fe.root,room);
                            self.challenge_editor.open(rules,view,&difficulty,&mode,towers,mods,picked);
                        }
                        // The editor's map buttons: its rules are kept (above), then the map is chosen as
                        // the Map pane's click does, or in the Content Browser's Maps tab (coop_custom_pick).
                        match self.coop_map_request.take(){
                            Some(false)=>{fe.coop_setup=true;fe.maps=None;next=Some(Screen::Maps);}
                            Some(true)=>{fe.coop_custom_pick=true;fe.mods_room=false;fe.mods_entry=1;fe.mods_from=Some(Screen::Menu(MenuPage::CoopLobby));next=Some(Screen::Menu(MenuPage::Mods));}
                            None=>{}
                        }
                        if menu.coop_changed(){fe.net.send(rrbtd6_coop::Command::Settings(menu.coop_settings(lobby_map.clone())));}
                        menu.bind_coop(&fe.net);
                    }
                    let join_submit=menu.take_join_submit();
                    let join_text=menu.join_text().map(str::to_owned);
                    let coop_modal=menu.coop_modal_open();
                    let m = &mut menu.node;
                    if page==MenuPage::Profile && m.clicked("Canvas/PlayerStatsScreen/Stats/Own/SettingsBtn") {self.account_ui.open(&fe.root);}
                    if page==MenuPage::CoopLobby {
                        let base="Canvas/CoopLobbyScreen/BgPanel/MapGroup/MapInfoPane";
                        // Rewards (CoopLobbyScreen.SetMap / SetGameMode -> LootPanel.Bind(GetVictoryLoot)):
                        // the Monkey Money a co-op win pays on this map, difficulty and mode.
                        let custom_code=fe.net.room.as_ref().and_then(|r|crate::custom_maps::code_of(&r.settings.map));
                        if custom_code.is_some(){fe.lobby_reward=None;}
                        if let (Some((entry,_)),Some(room),None)=(fe.list.get(fe.map),&fe.net.room,&custom_code){
                            let key=(entry.id.clone(),room.settings.difficulty,room.settings.mode);
                            if fe.lobby_reward.as_ref().is_none_or(|(k,_)|*k!=key){
                                let reward=room.settings.custom_mode.is_none().then(||coop_menu::mode_name(room.settings.difficulty,room.settings.mode)).flatten()
                                    .map(|mode:String|crate::local_profile::money_reward(&crate::local_profile::get(&fe.root),&crate::local_profile::map_id(&fe.root,&entry.id),&mode,true,entry.difficulty));
                                fe.lobby_reward=Some((key,reward));
                            }
                        }
                        let rewards="Canvas/CoopLobbyScreen/BgPanel/StandardMatchUI/Rewards";
                        let reward=fe.lobby_reward.as_ref().and_then(|(_,r)|*r).or(coop_menu::preview().then_some(150));
                        m.set_active(rewards,reward.is_some());
                        if let Some(reward)=reward{m.set_text(&format!("{rewards}/LootPanel/BaseLootItem (1)/Description"),&reward.to_string());}
                        if let Some(code)=&custom_code{
                            // A community custom map (the Custom rules' Custom Map): no built-in picture or medals.
                            m.set_sprite(&format!("{base}/MapMask/MapImage"),None);
                            m.set_text(&format!("{base}/MapName"),&format!("Custom Map {code}"));
                        } else if let Some((entry,_))=fe.list.get(fe.map){
                            account_preview::bind_lobby_medals(m,base,&entry.id);
                            m.set_sprite(&format!("{base}/MapMask/MapImage"),entry.sprite.as_deref());
                            m.set_text(&format!("{base}/MapName"),&loc.get(&entry.id).cloned().unwrap_or_else(||crate::spaced(&entry.id)));
                        }
                        // A player's info: their profile (this player's own, or the public profile they shared).
                        if let Some(slot)=bind_lobby_players(m,&fe.net,&fe.hero_data,&fe.hero_skins,coop_modal){
                            let other=if fe.net.slot==Some(slot){Some(None)}else{fe.net.public_profiles.get(&slot).cloned().map(Some)};
                            if let Some(other)=other{fe.lobby_profile=Some(other);next=Some(Screen::Menu(MenuPage::Profile));}
                        }
                        if m.clicked("Canvas/CoopLobbyScreen/LoadingObject/LoadingGame/Button"){fe.net.leave();next=Some(Screen::Menu(MenuPage::Social));}
                        fe.net.load_code_hidden(&fe.root);
                        if m.clicked("Canvas/CoopLobbyScreen/BgPanel/Code/SocialShareBtn"){
                            // The room's link when it has a short code (it opens the game into the room), else its invite;
                            // the tick shows a second.
                            if let Some(code)=&fe.net.room_code{macroquad::miniquad::window::clipboard_set(&rrbtd6_coop::codes::link(code));}
                            else if let Some(invite)=&fe.net.invite{macroquad::miniquad::window::clipboard_set(invite);}
                            fe.net.copied_at=Some(get_time());
                        }
                        if m.clicked("Canvas/CoopLobbyScreen/BgPanel/Code/HideCodeToggle"){let root=fe.root.clone();fe.net.toggle_code_hidden(&root);}
                        // (A custom map's document is fetched here first; Ready waits for it.)
                        if !coop_modal&&m.clicked("Canvas/CoopLobbyScreen/SelectionButton/ReadyButton")&&map_ready{fe.net.ready();}
                        if !coop_modal&&(!fe.net.active()||(fe.net.host&&fe.net.room.is_some()))&&!fe.net.error&&m.clicked(base){fe.coop_setup=true;fe.maps=None;next=Some(Screen::Maps);}
                    } else if page==MenuPage::JoinMatch {
                        // CoopJoinMatchScreen.OnGo: a code under five characters is InvalidCode (a popup);
                        // else ShowSearchingUi ("Looking for Game", Cancel) until the room opens.
                        let popup="CoopJoinMatchCanvas/CoopJoinScreen/LoadingObject";
                        let searching=fe.net.active()&&!fe.net.error&&fe.net.room.is_none();
                        if !searching&&(join_submit||m.clicked("CoopJoinMatchCanvas/CoopJoinScreen/ButtonGroup/BgPanel/Code/GoButton")){
                            let code=join_text.unwrap_or_default();
                            if code.chars().filter(|c|!c.is_whitespace()).count()<5{
                                let msg=loc.get("InvalidCode").map(String::as_str).unwrap_or("Please enter a valid code");
                                self.welcome.show("",msg);
                            }
                            else if fe.net.join(&fe.root,&code){self.coop_mods.reset();}
                        }
                        if fe.net.active()&&!fe.net.error&&fe.net.room.is_some(){next=Some(Screen::Menu(MenuPage::CoopLobby));}
                        m.set_active(popup,searching);
                        if searching
                            && let Some(sp)=m.find_mut(&format!("{popup}/LoadingGame/Image/Spinner")) {
                                sp.rt.rot = -((get_time() * (360.0 / 5.3166666)) % 360.0) as f32;
                            }
                        let looking=loc.get("CoopLookingForMatch").map(String::as_str).unwrap_or("Looking For Game...");
                        m.set_text(&format!("{popup}/LoadingGame/Text"),looking);
                        if searching&&m.clicked(&format!("{popup}/LoadingGame/Button")){fe.net.leave();}
                        // A room that couldn't be joined says why (JoinLobbyAsync's popup).
                        if fe.net.error&&!fe.net.status.is_empty(){
                            let reason=std::mem::take(&mut fe.net.status);fe.net.error=false;fe.net.leave();
                            self.welcome.show("",&reason);
                        }
                    } else if page == MenuPage::QuickMatch {
                        let base="CoopQuickMatchCanvas/CoopQuickMatchScreen/BgPanel";
                        for (path,key) in [("TrackText/InfoText","AnyMap"),("DifficultyText/InfoText","AnyDifficulty"),("ModeText/InfoText","AnyMode")] {
                            m.set_text(&format!("{base}/{path}"),loc.get(key).map(String::as_str).unwrap_or(key));
                        }
                    } else if page == MenuPage::Social {
                        let base=menu_pages::SOCIAL_BUTTONS;
                        m.set_active(menu_pages::SOCIAL_REJOIN,can_rejoin);
                        if can_rejoin&&m.clicked(menu_pages::SOCIAL_REJOIN){let root=fe.root.clone();fe.rejoining=fe.net.rejoin(&root);}
                        if m.clicked(&format!("{base}/JoinMatch")){next=Some(Screen::Menu(MenuPage::JoinMatch));}
                        if m.clicked(&format!("{base}/CreateMatch")){fe.net.queued_mods.clear();fe.coop_create=true;next=Some(Screen::Menu(MenuPage::CoopLobby));}
                        // Custom Content: Play opens the Content Browser, Create the Creator Hub
                        // (PlaySocialScreen.ViewBrowserBtnDown / MapEditorBtnDown). Quick Match,
                        // Team Events and the accolade / Featured controls have no service here: inert.
                        let panel="PlaySocialCanvas/PlaySocialScreen/Content/ContentBrowserPanel/Content/TopButtons";
                        for (name,entry) in [("Play",1u8),("Create",2u8)] {
                            if m.clicked(&format!("{panel}/{name}")){fe.mods_room=false;fe.mods_entry=entry;fe.mods_from=Some(Screen::Menu(MenuPage::Social));next=Some(Screen::Menu(MenuPage::Mods));}
                        }
                    } else if page == MenuPage::Knowledge {
                        if m.clicked("Canvas/KnowledgeMain/EnableDisableAllMK/MKOnOffToggle/OnOffHitBox")
                            && crate::local_profile::toggle_all_knowledge(&fe.root) {
                            account_preview::refresh_local(&fe.root);
                        }
                        for (i,name) in ["Primary", "Military", "Magic", "Support", "Heroes", "Powers"].iter().enumerate() {
                            if m.clicked(&format!("Canvas/KnowledgeMain/Buttons/{name}Btn")) {
                                fe.knowledge_category = i;
                                // KnowledgeSkillTree.Open: ShowPage places the page at once.
                                fe.knowledge_page = (i as f32,i as f32,1.0);
                                next = Some(Screen::Menu(MenuPage::KnowledgeTree));
                            }
                        }
                    } else if page == MenuPage::KnowledgeTree {
                        let base = "Canvas/KnowledgeSkillTree";
                        // PageLeft / PageRight: start from the current position, wrapping past either end.
                        let (pos,_,_) = fe.knowledge_page;
                        if m.clicked(&format!("{base}/TitleBox/PageLeftBtn")) {
                            fe.knowledge_page = if fe.knowledge_category == 0 {(pos,6.0+pos,0.0)} else {(pos,pos,0.0)};
                            fe.knowledge_category = (fe.knowledge_category+5)%6;
                        }
                        if m.clicked(&format!("{base}/TitleBox/PageRightBtn")) {
                            fe.knowledge_page = if fe.knowledge_category == 5 {(pos,pos-6.0,0.0)} else {(pos,pos,0.0)};
                            fe.knowledge_category = (fe.knowledge_category+1)%6;
                        }
                        // KnowledgeSkillTree.Update: smoothstep over pageTurnTime (0.3 s), then
                        // PositionPages puts page i at -pageWidth * (pagePos - i), wrapped to +-3 pages.
                        let (mut pos,start,mut timer) = fe.knowledge_page;
                        let current = fe.knowledge_category as f32;
                        if pos != current {
                            timer = (timer + get_frame_time() / 0.3).min(1.0);
                            let e = timer * -2.0 * timer * timer + timer * 3.0 * timer;
                            pos = current * e + (1.0 - e) * start;
                        }
                        fe.knowledge_page = (pos,start,timer);
                        for i in 0..6 {
                            let mut f = pos - i as f32;
                            if f < -3.0 { f += 6.0; } else if f > 3.0 { f -= 6.0; }
                            let path = format!("{base}/Pages/Page{}",i+1);
                            m.set_active(&path, f.abs() < 1.0);
                            if let Some(page) = m.find_mut(&path) { page.rt.pos.x = -6220.0 * f; }
                        }
                        let key = ["Primary Knowledge","Military Knowledge","Magic Knowledge","Support Knowledge","Heroes Knowledge","Powers Knowledge"][fe.knowledge_category];
                        let title = loc.get(key).map(|s| s.to_uppercase()).unwrap_or_else(|| key.to_uppercase());
                        m.set_text(&format!("{base}/TitleBox/TitleTxt"), &title);
                        menu.sync_knowledge_category(fe.knowledge_category);
                    }
                }
                if back&&page==MenuPage::Profile&&fe.from_lobby{
                    // Back from a profile opened in the lobby: to the lobby; the own profile next time.
                    fe.from_lobby=false;account_preview::view_other(None);fe.lobby_profile=None;fe.drop_profile=true;
                    next=Some(Screen::Menu(MenuPage::CoopLobby));
                } else if back {if page==MenuPage::CoopLobby{fe.net.leave();} next = Some(match page {
                    MenuPage::KnowledgeTree=>Screen::Menu(MenuPage::Knowledge),
                    MenuPage::CoopLobby|MenuPage::QuickMatch|MenuPage::JoinMatch=>Screen::Menu(MenuPage::Social),
                    MenuPage::Jukebox=>Screen::Settings,
                    MenuPage::Mods if fe.mods_room=>Screen::Menu(MenuPage::CoopLobby),
                    MenuPage::Mods=>fe.mods_from.take().unwrap_or(Screen::Main),
                    _=>Screen::Main,
                }); }
            }
            Screen::Loading | Screen::Upgrades => unreachable!(),
            Screen::Monkeys => {
                if let (Some(m), Some(g)) = (fe.monkeys.as_mut(), fe.catalog.as_ref()) {
                    const SETS: [&str; 4] = ["Primary", "Military", "Magic", "Support"];
                    for (i, set) in SETS.iter().enumerate() {
                        let p = format!("{MONKEYS}/TowerSetButtons/{set}");
                        if m.clicked(&p) { fe.monkey_set = i; }
                    }
                    if m.clicked(&format!("{MONKEYS}/PageLeftBtn/Button")) || is_key_pressed(KeyCode::Left) {
                        fe.monkey_set = (fe.monkey_set + 3) % 4;
                    }
                    if m.clicked(&format!("{MONKEYS}/PageRightBtn/Button")) || is_key_pressed(KeyCode::Right) {
                        fe.monkey_set = (fe.monkey_set + 1) % 4;
                    }
                    for (i, set) in SETS.iter().enumerate() {
                        m.set_active(&format!("{MONKEYS}/TowerSetButtons/{set}/BgSelectedGlow"), i == fe.monkey_set);
                    }
                    let towers: Vec<_> = g.shop.iter().enumerate().filter(|(_,t)| !t.hero && t.set == 1 << fe.monkey_set).collect();
                    for i in 0..8 {
                        let row = if i < 4 { "TopRow" } else { "BottomRow" };
                        let p = format!("{MONKEYS}/Towers/{row}/Monkey_{}", i + 1);
                        m.set_active(&p, i < towers.len());
                        let Some((index,t)) = towers.get(i) else { continue };
                        let button = format!("{p}/Button");
                        // MonkeyButton.Init loads TowerModel.portrait (the 000 MonkeyPortraits sprite), not the
                        // shop icon; the icon is only a fallback for a missing export.
                        let fallback = format!("{}Icon", t.id);
                        let portrait = crate::menus::portrait_name(&mut self.sprites, &t.id, "000", None);
                        let icon = portrait.as_deref().or_else(|| t.icon.as_deref().filter(|n| self.sprites.has(n)))
                            .or_else(|| self.sprites.has(&fallback).then_some(fallback.as_str()));
                        m.set_sprite(&format!("{button}/Monkey"), icon);
                        m.set_active(&format!("{button}/Monkey"), icon.is_some());
                        // HYPOTHESIS P-PORTRAITRECT: the portraits are 1024-pixel squares drawn into the
                        // 690 image; three exports come out trimmed (Wizard 632x1007, Ninja 871x802,
                        // Skywarden 1024x953), so each is drawn at 690/1024 per pixel, centred
                        // (recording menu_monkeys_magic: neither stretched, the Ninja that much smaller).
                        let px = icon.and_then(|n| self.sprites.get(n)).map(|s| vec2(s.tex.width(), s.tex.height()));
                        if let (Some(px), Some(node)) = (px, m.find_mut(&format!("{button}/Monkey"))) {
                            node.rt.size = px * (690.0 / 1024.0);
                        }
                        // MonkeyButton.Init: TowerContainerSpritesAsset.standard[towerSet] (the plain cards;
                        // the "Large" sunburst set is the upgrade screen portrait's).
                        m.set_sprite(&format!("{button}/Bg"), Some(["TowerContainerPrimary", "TowerContainerMilitary", "TowerContainerMagic", "TowerContainerSupport"][fe.monkey_set]));
                        m.set_text(&format!("{button}/MonkeyName"), loc.get(&t.id).map(String::as_str).unwrap_or(&t.id));
                        // MonkeyButton.Init: "XP: {towerXp:N0}" (Monkey XP is a usage record here: nothing
                        // to unlock, so no pip, lock or gift).
                        m.set_active(&format!("{button}/XpAmount"), true);
                        m.set_text(&format!("{button}/XpAmount"), &format!("{}: {}", loc.get("XP").map(String::as_str).unwrap_or("XP"),
                            crate::tower_xp::format_n0(crate::tower_xp::get(&fe.root, &t.id))));
                        for child in ["SeenCount","Locked","Giftbox","GiftboxUnlock","GiftboxFillbar","QuestLevelUnlock","NewTowerDot"] {
                            m.set_active(&format!("{button}/{child}"), false);
                        }
                        for part in ["Monkey","Bg"] {
                            if let Some(img)=m.find_mut(&format!("{button}/{part}")).and_then(|n|n.img.as_mut()){img.gray=false;}
                        }
                        if m.clicked(&button) {
                            browse = Some(*index);
                            next = Some(Screen::Upgrades);
                        }
                    }
                }
                if back { next = Some(Screen::Main); }
            }
            Screen::Heroes => {
                if let Some(m) = fe.heroes_ui.as_mut() {
                    if let Some(began) = fe.hero_open_animation
                        && apply_animation(m, &fe.hero_runtime, "HeroDetailsAnimation3", "Open3", Some((get_time()-began) as f32)) {
                            fe.hero_open_animation = None;
                        }
                    if let Some(began) = fe.hero_swap_animation
                        && apply_animation(m, &fe.hero_runtime, "HeroSwapAnimation", "SwapIn", Some((get_time()-began) as f32)) {
                            fe.hero_swap_animation = None;
                        }
                    if let Some(began) = fe.hero_select_fx
                        && apply_animation(m, &fe.hero_runtime, "SelectedHeroFx", "SelectHeroFx", Some((get_time()-began) as f32)) {
                            fe.hero_select_fx = None;
                            m.set_active(&format!("{HERO}/HeroDetail/SelectFx"), false);
                        }
                    let total = hero_collection_total(&fe.hero_data);
                    m.set_text(&format!("{HERO}/LeftSideGroup/HeroCount"), &format!("{total}/{total}"));
                    let input = ScrollInput { pointer: mouse_position().into(), pressed: is_mouse_button_pressed(MouseButton::Left),
                        held: is_mouse_button_down(MouseButton::Left), released: is_mouse_button_released(MouseButton::Left),
                        wheel: crate::hud::wheel_notches(), dt: get_frame_time(), scale: s };
                    let roster_view = format!("{HERO}/LeftSideGroup/VerticalGroup/HeroSelectButtons/SelectHero");
                    let limit = scroll_limit(m, &roster_view, HERO_GRID, s);
                    let roster_click = fe.hero_scrolls[0].update(&mut fe.hero_drag, 0,
                        m.rect(&roster_view).unwrap_or_default(), limit, input);
                    if let Some(grid) = m.find_mut(HERO_GRID) { grid.rt.pos.y = fe.hero_scrolls[0].offset; }
                    for (i, h) in fe.heroes.iter().enumerate() {
                        let p = format!("{HERO_GRID}/Hero{i}");
                        if roster_click && m.rect(&p).is_some_and(|r| r.contains(input.pointer)) {
                            if fe.hero_index != i {
                                fe.hero_swap_animation = Some(get_time());
                                fe.hero_select_fx = None;
                                m.set_active(&format!("{HERO}/HeroDetail/SelectFx"), false);
                            }
                            fe.hero_index = i; fe.hero_level = 1; fe.hero_scrolls[1] = ScrollState::default();
                        }
                        let skin = selected_skin(&fe.hero_data, &fe.hero_skins, &h.id);
                        let icon = skin["icon_square"].as_str().and_then(|s| s.strip_suffix(".png"));
                        m.set_sprite(&format!("{p}/Hero"), icon);
                        m.set_active(&format!("{p}/BgSelectedGlow"), i == fe.hero_index);
                        m.set_active(&format!("{p}/SelectedTick"), Some(&h.id) == fe.selected_hero.as_ref());
                    }
                    if let Some(h) = fe.heroes.get(fe.hero_index) {
                        let name = loc.get(&h.id).cloned().unwrap_or_else(|| crate::spaced(&h.id));
                        m.set_text(&format!("{HERO}/TopDetail/HeroName/TextName"), &name);
                        if fe.skin_owner.as_deref() != Some(&h.id) {
                            if let (Some(grid),Some(template)) = (m.find_mut(SKIN_GRID),fe.skin_template.as_ref()) {
                                grid.children = fe.hero_data[&h.id]["skins"].as_array().into_iter().flatten().enumerate().map(|(i,skin)| {
                                    let mut node = template.clone();
                                    node.name = format!("Skin{i}");
                                    node.active = true;
                                    node.hide_named(&["NewBanner", "NewGlow", "Notification", "OrigionalCashText", "Buy", "ComingSoonBanner", "StoreIcon", "HeroButtonUnlockEffect"]);
                                    node.set_sprite("HeroIcon",skin["icon"].as_str().and_then(|s|s.strip_suffix(".png")));
                                    node
                                }).collect();
                            }
                            fe.skin_owner = Some(h.id.clone());
                            fe.hero_scrolls[2] = ScrollState::default();
                        }
                        let skin_view = format!("{HERO}/RightSideGroup/SkinButtons/Viewport");
                        let skin_limit = scroll_limit(m, &skin_view, SKIN_GRID, s);
                        let skin_click = fe.hero_scrolls[2].update(&mut fe.hero_drag, 2,
                            m.rect(&skin_view).unwrap_or_default(), skin_limit, input);
                        if let Some(grid) = m.find_mut(SKIN_GRID) { grid.rt.pos.y = fe.hero_scrolls[2].offset; }
                        for (i,skin) in fe.hero_data[&h.id]["skins"].as_array().into_iter().flatten().enumerate() {
                            let path = format!("{SKIN_GRID}/Skin{i}");
                            if skin_click && m.rect(&path).is_some_and(|r| r.contains(input.pointer))
                                && let Some(id) = skin["id"].as_str() {
                                    fe.hero_skins.insert(h.id.clone(),id.into());
                                    out = Some(FrontAction::SelectSkin { hero:h.id.clone(), skin:id.into() });
                                }
                            let current = selected_skin(&fe.hero_data, &fe.hero_skins, &h.id);
                            m.set_active(&format!("{path}/SelectedIcon"), current["id"] == skin["id"]);
                        }
                        let skin = selected_skin(&fe.hero_data, &fe.hero_skins, &h.id);
                        let short = skin["short_description"].as_str().and_then(|k| loc.get(k)).map(String::as_str).unwrap_or("");
                        m.set_text(&format!("{HERO}/TopDetail/HeroName/HeroType"), short);
                        let description = skin["description"].as_str().and_then(|k| loc.get(k)).map(String::as_str).unwrap_or("");
                        m.set_text(&format!("{HERO_LEVELS}/InfoPanel/Description"), description);
                        if fe.hero_bg.as_deref() != skin["id"].as_str() {
                            if let Some(name) = skin["font_material"].as_str().and_then(|s| s.split(',').nth(1))
                                && let (Some(style), Some(text)) = (fe.hero_materials.get(name),
                                    m.find_mut(&format!("{HERO}/TopDetail/HeroName/TextName")).and_then(|n| n.txt.as_mut())) {
                                    text.style = crate::ui::TmpStyle::from_json(style);
                                }
                            let bg = skin["background"].as_str().and_then(|file| {
                                Node::load(&fe.dir.join(file.replace(".prefab", ".json")))
                            });
                            if let (Some(container), Some(bg)) = (m.find_mut(&format!("{HERO}/HeroBgContainer")), bg) {
                                container.children = vec![bg];
                            }
                            fe.hero_bg = skin["id"].as_str().map(str::to_owned);
                        }
                        let panel = format!("{HERO}/UpgradeDescriptions/UpgradesScrollExpand");
                        if m.clicked(&format!("{panel}/SwapInfo/Button")) || m.clicked(&format!("{panel}/SwapInfo/Button (1)")) {
                            fe.hero_levels_expanded = !fe.hero_levels_expanded;
                            fe.hero_scrolls[1].offset = 0.0;
                            fe.hero_panel_animation = Some((
                                if fe.hero_levels_expanded { "UpgradesListExpanded" } else { "UpgradesListExpandDown" }, get_time()));
                        }

                        if let Some((clip, began)) = fe.hero_panel_animation
                            && apply_animation(m, &fe.hero_runtime, "UpgradesList", clip, Some((get_time()-began) as f32)) {
                                fe.hero_panel_animation = None;
                            }
                        let level_view = format!("{panel}/Viewport");
                        let limit = scroll_limit(m, &level_view, HERO_LEVELS, s);
                        let level_click = fe.hero_scrolls[1].update(&mut fe.hero_drag, 1,
                            m.rect(&level_view).unwrap_or_default(), limit, input);
                        if let Some(levels) = m.find_mut(HERO_LEVELS) { levels.rt.pos.y = fe.hero_scrolls[1].offset; }
                        for level in 1..=20 {
                            let suffix = if level == 1 { String::new() } else { format!(" ({})", level - 1) };
                            let card = format!("{HERO_LEVELS}/UpgradePanel{suffix}");
                            m.set_text(&format!("{card}/GroupLayout/LevelContainer/Text"), &level.to_string());
                            // SetupHeroTiers uses SkinData.alternateLocsName when provided (e.g. He-Man).
                            let loc_id = skin["alternate_locs"].as_str().filter(|s| !s.is_empty()).unwrap_or(&h.id);
                            let text = loc.get(&format!("{loc_id} Level {level} Description")).map(String::as_str).unwrap_or("");
                            m.set_text(&format!("{card}/GroupLayout/Description"), text);
                            if level_click && m.rect(&card).is_some_and(|r| r.contains(input.pointer)) { fe.hero_level = level; }
                            m.set_active(&format!("{card}/SelectedGlow"), fe.hero_level == level);
                            m.set_active(&format!("{card}/GroupLayout/StoreItem"), false);
                            let ability = fe.hero_level_data[&h.id][level.to_string()]["ability"].as_str();
                            let icon = ability.and_then(|name| crate::ui::find_ability_icon(&self.ability_icons, &self.icons, name));
                            let active = ability.is_some();
                            let group = format!("{card}/GroupLayout");
                            m.set_active(&format!("{group}/LevelContainer/Image"), !active && level != 20);
                            m.set_active(&format!("{group}/LevelContainer/Image Gold"), active && level != 20);
                            m.set_active(&format!("{group}/LevelContainer/Image Gold20"), level == 20);
                            m.set_active(&format!("{group}/Ability"), icon.is_some());
                            m.set_sprite(&format!("{group}/Ability/Icon"), icon.as_deref());
                        }
                        let image = skin["portraits"].as_array().and_then(|ps| ps.iter().filter(|p| p["level"].as_u64().unwrap_or(1) <= fe.hero_level as u64).max_by_key(|p| p["level"].as_u64().unwrap_or(1)))
                            .and_then(|p| p["image"].as_str()).and_then(|s| s.strip_suffix(".png"));
                        m.set_sprite(&format!("{HERO}/HeroDetail/HeroPortrait"), image);
                        if let Some(img) = m.find_mut(&format!("{HERO}/HeroDetail/HeroPortrait")).and_then(|n| n.img.as_mut()) { img.preserve = true; }
                        let selected = Some(&h.id) == fe.selected_hero.as_ref();
                        m.set_active(&format!("{HERO}/HeroSelectCosts/Selected Text"), selected);
                        m.set_active(&format!("{HERO}/HeroSelectCosts/SelectHero"), !selected);
                        m.set_text(&format!("{HERO}/HeroSelectCosts/SelectHero/Text"), loc.get("Select").map(String::as_str).unwrap_or("Select"));
                        m.set_text(&format!("{HERO}/HeroSelectCosts/Selected Text"), loc.get("Selected").map(String::as_str).unwrap_or("Selected"));
                        for p in ["InGameCost", "Selected Text/InGameCost"] {
                            m.set_text(&format!("{HERO}/HeroSelectCosts/{p}/InGameCostText"), &crate::hud::money(h.cost));
                        }
                        if !selected && m.clicked(&format!("{HERO}/HeroSelectCosts/SelectHero")) {
                            fe.selected_hero = Some(h.id.clone());
                            fe.hero_select_fx = Some(get_time());
                            m.set_active(&format!("{HERO}/HeroDetail/SelectFx"), true);
                            out = Some(FrontAction::SelectHero(h.id.clone()));
                        }
                    }
                }
                if back {
                    fe.hero_select_fx = None;
                    if let Some(m) = fe.heroes_ui.as_mut() { m.set_active(&format!("{HERO}/HeroDetail/SelectFx"), false); }
                    next = Some(fe.hero_from);
                }
            }
            Screen::Maps => {
                let maps = fe.tier_maps();
                let pages = maps.len().div_ceil(6).max(1);
                fe.page = fe.page.min(pages - 1);
                if let Some(m) = fe.maps.as_mut() {
                    // Custom Match (single player): a new one opens the rules editor, Continue
                    // (while one is saved) its save.
                    if !fe.coop_setup {
                        // Ours (DEVIATIONS.md), in the Mod Manager button's style at its height: a pair
                        // (added once the foreground, whose button it copies, is loaded).
                        if m.find(&format!("{MAPS}/{CUSTOM_BTN}")).is_none() {
                            let mod_manager = fe.fore.as_ref().and_then(|f| f.find(&format!("{FORE}/ButtonsLayoutGroup/ModManager/ModManagerButton")).cloned());
                            for (name, label, above) in [(CUSTOM_BTN, "Custom Match", 514.0)] {
                                if let (Some(base), Some(screen)) = (mod_manager.as_ref(), m.find_mut(MAPS)) {
                                    screen.children.push(crate::challenge_editor::corner_button(base, name, label, above));
                                }
                            }
                        }
                        // (Not while its map is being picked.)
                        let shown=fe.adv.custom_match_button&&fe.solo_custom.is_none();
                        m.set_active(&format!("{MAPS}/{CUSTOM_BTN}"),shown);
                        // MapSelectScreen.OpenMapBrowser: the Content Browser ("map select"), as Browse
                        // Community; back returns here.
                        let community=!fe.coop_setup&&fe.solo_custom.is_none();
                        m.set_active(&format!("{MAPS}/CommunityBtn"),community);
                        // (Its PipEventChecker "new" marks: nothing community-side is tracked as unseen.)
                        m.set_active(&format!("{MAPS}/CommunityBtn/NewIcon"),false);
                        m.set_active(&format!("{MAPS}/CommunityBtn/NewRibbon"),false);
                        if community&&m.clicked(&format!("{MAPS}/CommunityBtn")){
                            fe.mods_room=false;fe.mods_entry=1;fe.mods_from=Some(Screen::Maps);
                            next=Some(Screen::Menu(MenuPage::Mods));
                        }
                        if shown&&m.clicked(&format!("{MAPS}/{CUSTOM_BTN}")){
                            let map=fe.list.get(fe.map).map(|(_,key)|key.clone()).unwrap_or_default();
                            fe.solo_custom=Some(SoloCustom{rules:rrbtd6_coop::Challenge::default(),mods:Vec::new(),map});
                            next=Some(Screen::Difficulty);
                        }
                    }
                    for (t, name) in TIERS.iter().enumerate() {
                        let p = format!("{MAPS}/MapDifficulties/{name}");
                        m.set_active(&format!("{p}/BgSelectedGlow"), t == fe.tier);
                        if m.clicked(&p) {
                            fe.tier = t;
                            fe.page = 0;
                        }
                    }
                    // Six maps a page (Map_1..Map_6), paged with the mouse wheel / arrow keys.
                    for k in 0..6 {
                        let slot = format!("{MAPS}/LayoutGroup/MapsAndPipsGroup/Maps/Map_{}", k + 1);
                        let b = format!("{slot}/Map_{}", k + 1);
                        let i = maps.get(fe.page * 6 + k).copied();
                        m.set_active(&slot, i.is_some());
                        let Some(i) = i else { continue };
                        let (e, key) = &fe.list[i];
                        // (Our own map saves, saved_games.rs, as the imported ones.)
                        m.set_active(&format!("{b}/Continue"),!fe.coop_setup&&(crate::saved_games::summary(&fe.root,key).is_some()||account_preview::saved_game(&e.id).is_some()));
                        m.set_sprite(&format!("{b}/MapMask/MapImage"), e.sprite.as_deref());
                        let name = loc.get(&e.id).cloned().unwrap_or_else(|| crate::spaced(&e.id));
                        m.set_text(&format!("{b}/Text"), &name);
                        if let Some(level) = account_preview::bind_map_mode(m,&b,&e.id,fe.coop_setup) {
                            // borderAnimator (EmptyMedalContainerStates) holds the state for the level;
                            // the CHIMPS glint / sparkle trail clips loop while their objects are shown.
                            let play = |m: &mut Node, path: &str, controller: &str, clip_index: usize, looped: bool| {
                                let Some(data) = fe.map_animators.get(path) else { return };
                                let clip = &data["animators"][0]["clips"][clip_index];
                                let length = (clip["stop"].as_f64().unwrap_or(0.0) - clip["start"].as_f64().unwrap_or(0.0)).max(1e-3);
                                let time = if looped { Some(get_time().rem_euclid(length) as f32) } else { None };
                                apply_animation(m, data, controller, clip["name"].as_str().unwrap_or(""), time);
                            };
                            play(m, &format!("{b}/EmptyMedalContainer"), "EmptyMedalContainerStates", level as usize, false);
                            if level == 3 { play(m, &format!("{b}/ChimpsGlintsFxGold"), "MapGlintVfxAnimation", 0, true); }
                            if level == 4 { play(m, &format!("{b}/ChimpsSparklesFxHematite"), "MapSparkleVfxAnimation", 0, true); }
                            // MapButton.ShowMedal: a completed (already seen) medal sits in MapMedal "Unlocked";
                            // the CHIMPS medals' GodRay/NewMedal then loops MedalGlowVfxAnimation.
                            for group in ["Medals", "CoopMedals"] {
                                for difficulty in ["Easy", "Medium", "Hard"] {
                                    let row = format!("{b}/{group}/{difficulty}");
                                    let shown: Vec<String> = m.find(&row).filter(|r| r.active).map(|r| r.children.iter()
                                        .filter(|c| c.active).map(|c| c.name.clone()).collect()).unwrap_or_default();
                                    for medal in shown {
                                        let path = format!("{row}/{medal}");
                                        play(m, &path, "MapMedal", 2, false);
                                        if medal == "Clicks" || medal == "SpecialClicks" {
                                            play(m, &format!("{path}/GodRay/NewMedal"), "MedalGlowVfxAnimation", 0, true);
                                        }
                                    }
                                }
                            }
                        }
                        if m.clicked(&b) && fe.solo_custom.is_some() {
                            // The Custom match's map: back to its rules.
                            if let Some(sc)=fe.solo_custom.as_mut(){sc.map=fe.list[i].1.clone();}
                            fe.solo_open=true;
                        } else if m.clicked(&b) {
                            fe.map = i;
                            if fe.coop_setup{
                                let settings=fe.pages.get(&MenuPage::CoopLobby).map(|p|p.coop_settings(e.id.clone())).unwrap_or(rrbtd6_coop::Settings{map:e.id.clone(),..Default::default()});
                                fe.net.host_or_update(&fe.root,settings);
                            }
                            next = Some(if fe.coop_setup{Screen::Menu(MenuPage::CoopLobby)}else{Screen::Difficulty});
                        }
                    }
                    // Not in BTD6: Advanced > Scroll Maps with Mouse Wheel (off: the wheel does nothing).
                    // A page per MAP_WHEEL_NOTCHES notches, the count dropping back after a pause.
                    const MAP_WHEEL_NOTCHES: f32 = 2.0;
                    let wheel = if fe.adv.map_wheel { crate::hud::wheel_notches() } else { 0.0 };
                    let now = get_time();
                    if wheel != 0.0 {
                        if now - fe.map_wheel_t > 0.6 { fe.map_wheel = 0.0; }
                        fe.map_wheel_t = now;
                        fe.map_wheel += wheel;
                    }
                    let wheel_right = fe.map_wheel <= -MAP_WHEEL_NOTCHES;
                    let wheel_left = fe.map_wheel >= MAP_WHEEL_NOTCHES;
                    if wheel_right || wheel_left {
                        fe.map_wheel = 0.0;
                    }
                    let right = m.clicked(&format!("{MAPS}/PageRightBtn/Button")) || is_key_pressed(KeyCode::Right) || wheel_right;
                    let left = m.clicked(&format!("{MAPS}/PageLeftBtn/Button")) || is_key_pressed(KeyCode::Left) || wheel_left;
                    if right{
                        if fe.page+1<pages{fe.page+=1;}
                        else if fe.tier+1<TIERS.len(){fe.tier+=1;fe.page=0;}
                    }else if left{
                        if fe.page>0{fe.page-=1;}
                        else if fe.tier>0{
                            fe.tier-=1;fe.page=fe.list.iter().filter(|(map,_)|map.difficulty==fe.tier).count().div_ceil(6).saturating_sub(1);
                        }
                    }
                    m.set_active(&format!("{MAPS}/PageRightBtn"),fe.page+1<pages || fe.tier+1<TIERS.len());
                    m.set_active(&format!("{MAPS}/PageLeftBtn"),fe.page>0 || fe.tier>0);
                    // One pip per page of every difficulty (the game's MapPips run on across the
                    // tiers: the selected tier's pages sit at their place in the whole row).
                    let tier_pages:Vec<usize>=(0..TIERS.len()).map(|t|fe.list.iter().filter(|(map,_)|map.difficulty==t).count().div_ceil(6).max(1)).collect();
                    let all_pages:usize=tier_pages.iter().sum();
                    let at=tier_pages[..fe.tier.min(TIERS.len())].iter().sum::<usize>()+fe.page;
                    let pips_path = format!("{MAPS}/LayoutGroup/MapsAndPipsGroup/MapPips");
                    if let Some(pips) = m.find_mut(&pips_path) {
                        pips.active = all_pages > 1;
                        if pips.children.len() != all_pages {
                            pips.children = (0..all_pages).map(|i| {
                                let mut pip = fe.map_pip.clone();
                                pip.name = format!("Pip{i}");
                                pip.active = true;
                                pip.rt.size = vec2(64.0, 64.0);
                                pip
                            }).collect();
                        }
                        for (i, pip) in pips.children.iter_mut().enumerate() {
                            pip.set_active("On", i == at);
                        }
                    }
                    for i in 0..all_pages {
                        if m.clicked(&format!("{pips_path}/Pip{i}")) {
                            let mut rest=i;
                            for (t,&n) in tier_pages.iter().enumerate(){
                                if rest<n{fe.tier=t;fe.page=rest;break;}
                                rest-=n;
                            }
                        }
                    }
                }
                if back && fe.solo_custom.is_some() {
                    // (Picking the Custom match's map: back to its rules.)
                    fe.solo_open = true;
                } else if back {
                    // (Picking a co-op room's map: back to the room.)
                    next = Some(if fe.coop_setup{Screen::Menu(if fe.net.active(){MenuPage::CoopLobby}else{MenuPage::Social})}else{Screen::Main});
                }
            }
            Screen::Difficulty if fe.solo_custom.is_some() => {
                // The single-player Custom Match screen (ours, DEVIATIONS.md): the difficulty
                // screen's layout and its Continue Saved Game panel, with Edit Match and Start.
                let saved=crate::saved_games::summary(&fe.root,crate::saved_games::CUSTOM_KEY);
                let sc=fe.solo_custom.clone().unwrap_or_else(||unreachable!("checked"));
                let map_name=match crate::custom_maps::code_of(&sc.map){
                    Some(code)=>format!("Custom Map {code}"),
                    None=>fe.list.iter().find(|(_,k)|*k==sc.map).map(|(e,_)|loc.get(&e.id).cloned().unwrap_or_else(||crate::spaced(&e.id))).unwrap_or_default(),
                };
                let mods=match sc.mods.len(){0=>"no mods".to_owned(),1=>"1 mod".to_owned(),n=>format!("{n} mods")};
                if let Some(m)=fe.diff.as_mut(){
                    custom_match_nodes(m);
                    m.set_active(&format!("{DIFF}/Difficulties"),false);
                    for n in ["CustomTitle","CustomSummary","EditMatch","StartMatch"]{m.set_active(&format!("{DIFF}/{n}"),true);}
                    m.set_text(&format!("{DIFF}/CustomSummary"),&format!("{map_name}  -  {mods}"));
                    let base=format!("{DIFF}/ContinueSavedGame");
                    m.set_active(&base,saved.is_some());
                    if let Some(saved)=saved.as_ref(){
                        let raw_mode=saved["modeName"].as_str().unwrap_or("Standard");
                        let raw_diff=saved["mapDifficulty"].as_str().unwrap_or("");
                        let mode_key=if raw_mode=="Clicks"{"Mode Clicks".to_owned()}else{format!("Mode {raw_mode}")};
                        let mode_txt=loc.get(&mode_key).or_else(||loc.get(raw_mode)).map(String::as_str).unwrap_or(raw_mode);
                        let diff_txt=loc.get(raw_diff).map(String::as_str).unwrap_or(raw_diff);
                        let round_txt=loc.get("Continue Round").map(String::as_str).unwrap_or("Round {0}").replace("{0}",&saved["round"].as_u64().unwrap_or(0).to_string());
                        m.set_text(&format!("{base}/Body"),&format!("{mode_txt} - {diff_txt}\n{round_txt}"));
                        if m.clicked(&format!("{base}/Continue")){out=Some(FrontAction::ContinueCustom);}
                    }
                    if m.clicked(&format!("{DIFF}/EditMatch")){fe.solo_open=true;}
                    if m.clicked(&format!("{DIFF}/StartMatch")){
                        let mode=crate::community_index::mode_name("Medium","Standard").unwrap_or_else(||"Medium".into());
                        let planned=crate::community_index::Planned{map:sc.map.clone(),mode,challenge:sc.rules.clone(),mods:sc.mods.clone()};
                        match start_custom(saved.is_some(),planned){
                            CustomStart::Play(p)=>{out=Some(FrontAction::PlayCustom(p));fe.solo_custom=None;}
                            CustomStart::Confirm(p)=>{
                                let t=|k:&str,d:&str|loc.get(k).cloned().unwrap_or_else(||d.to_owned());
                                if fe.save_warning.open_overwrite(&fe.root,CUSTOM_OVERWRITE.into(),String::new(),&t("Overwrite save heading","Overwrite save?"),
                                    "Starting will erase your current custom match save. Are you sure?",&t("Ok","Ok"),&t("Cancel","Cancel")){fe.solo_pending=Some(p);}
                            }
                        }
                    }
                }
                if back{fe.solo_custom=None;next=Some(Screen::Maps);}
            }
            Screen::Difficulty => {
                if let Some(m) = fe.diff.as_mut() {
                    m.set_active(&format!("{DIFF}/Difficulties"),true);
                    for n in ["CustomTitle","CustomSummary","EditMatch","StartMatch"]{m.set_active(&format!("{DIFF}/{n}"),false);}
                    if let Some((entry,_))=fe.list.get(fe.map){
                        let own=(!fe.coop_setup).then(||crate::saved_games::summary(&fe.root,&fe.list[fe.map].1)).flatten();
                        let saved=own.clone().or_else(||(!fe.coop_setup).then(||account_preview::saved_game(&entry.id)).flatten());
                        let base=format!("{DIFF}/ContinueSavedGame");
                        m.set_active(&base,saved.is_some());
                        if let Some(saved)=saved{
                            let raw_mode = saved["modeName"].as_str().unwrap_or("Standard");
                            let raw_diff = saved["mapDifficulty"].as_str().unwrap_or("");
                            let mode_key = if raw_mode == "Clicks" { "Mode Clicks".to_owned() } else { format!("Mode {raw_mode}") };
                            let mode_txt = loc.get(&mode_key).or_else(|| loc.get(raw_mode)).map(String::as_str).unwrap_or(raw_mode);
                            let diff_txt = loc.get(raw_diff).map(String::as_str).unwrap_or(raw_diff);
                            let round_txt = loc.get("Continue Round").map(String::as_str).unwrap_or("Round {0}").replace("{0}", &saved["round"].as_u64().unwrap_or(0).to_string());
                            m.set_text(&format!("{base}/Body"),&format!("{mode_txt} - {diff_txt}\n{round_txt}"));
                            if own.is_some()&&m.clicked(&format!("{base}/Continue")){
                                // (Our own save: ContinueSavedGame's Continue loads it.)
                                out=Some(FrontAction::Continue{map:fe.list[fe.map].1.clone(),mods:None});
                            }else if m.clicked(&format!("{base}/Continue"))||m.clicked(&format!("{base}/Replay")){
                                let map=fe.list[fe.map].1.clone();
                                let difficulty=DIFFICULTIES.iter().position(|&d|Some(d)==saved["mapDifficulty"].as_str()).unwrap_or(1);
                                let mode=MODE_BUTTONS[difficulty].iter().find(|(id,_)|Some(*id)==saved["modeName"].as_str())
                                    .map(|(_,mode)|*mode).unwrap_or(DIFFICULTIES[difficulty]);
                                fe.save_warning.open(&fe.root,map,mode.into(),&saved);
                            }
                        }
                    }
                    if let Some((entry,_))=fe.list.get(fe.map){
                        for name in DIFFICULTIES {
                            let (amount,first)=account_preview::difficulty_reward(&entry.id,entry.difficulty as u32,name,fe.coop_setup);
                            let base=format!("{DIFF}/Difficulties/{name}/Button/Rewards");
                            m.set_text(&format!("{base}/RewardsTitle"),loc.get("Rewards").map(String::as_str).unwrap_or("REWARDS:"));
                            for (group,on) in [("LargeAmount",first),("SmallAmount",!first)]{
                                m.set_active(&format!("{base}/MMRewardsDifficultyScreen/{group}"),on);
                                m.set_text(&format!("{base}/MMRewardsDifficultyScreen/{group}/CashReward"),&amount.to_string());
                            }
                        }
                    }
                    for (d, name) in DIFFICULTIES.iter().enumerate() {
                        if m.clicked(&format!("{DIFF}/Difficulties/{name}/Button")) {
                            fe.difficulty = d;
                            next = Some(Screen::Modes);
                        }
                    }
                }
                if back {
                    next = Some(Screen::Maps);
                }
            }
            Screen::Settings => {
                if m_click(fe.settings.as_ref(),&format!("{SETTINGS}/Panel/MainPanel/MainSettings/Jukebox/JukeboxButton")){
                    next=Some(Screen::Menu(MenuPage::Jukebox));
                }
                // The jukebox tick (useJukeBox): JukeBoxCheckClicked / ShowJukeBoxTick.
                if m_click(fe.settings.as_ref(),&format!("{SETTINGS}/Panel/MainPanel/MainSettings/Jukebox/EnableCheck")){jukebox::toggle_use_jukebox(&fe.root);}
                let on=jukebox::use_jukebox(&fe.root);
                if let Some(m)=fe.settings.as_mut(){m.set_active(&format!("{SETTINGS}/Panel/MainPanel/MainSettings/Jukebox/EnableCheck/Tick"),on);}
                if let Some(m) = fe.settings.as_mut() {
                    // Sliders: press on one and drag (UnityEngine.UI.Slider, left to right).
                    let (mx, _) = mouse_position();
                    if !is_mouse_button_down(MouseButton::Left) {
                        fe.drag = None;
                    }
                    let before = fe.sliders;
                    for (k, row) in SLIDER_ROWS.iter().enumerate() {
                        let sl = format!("{SETTINGS}/Panel/MainPanel/MainSettings/SFX/{row}/Slider");
                        if m.clicked(&sl) {
                            fe.drag = Some(k);
                        }
                        if fe.drag == Some(k)
                            && let Some(r) = m.rect(&format!("{sl}/Handle Slide Area")) {
                                fe.sliders[k] = ((mx - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                            }
                        crate::menus::set_slider(m, &sl, fe.sliders[k]);
                        let pct = if k == 3 { 50.0 + fe.sliders[k] * 100.0 } else { fe.sliders[k] * 100.0 };
                        m.set_text(&format!("{SETTINGS}/Panel/MainPanel/MainSettings/SFX/{row}/PercentText"), &format!("{}%", pct.round()));
                    }
                    crate::controller::speed_slider(m, &format!("{SETTINGS}/Panel/MainPanel/MainSettings/SFX/CursorSpeed"), &fe.root);
                    if fe.sliders[..3] != before[..3] {
                        out = Some(FrontAction::Volume([fe.sliders[0], fe.sliders[1], fe.sliders[2]]));
                    } else if fe.sliders[3] != before[3] {
                        out = Some(FrontAction::CursorScale(0.5 + fe.sliders[3]));
                    }
                }
                if m_click(fe.settings.as_ref(), &format!("{SETTINGS}/Panel/Buttons/Accessibility/Button")) {
                    next = Some(Screen::Advanced);
                }
                if m_click(fe.settings.as_ref(), &format!("{SETTINGS}/Panel/Buttons/HotkeysButton/Button")) {
                    next = Some(Screen::Hotkeys);
                }
                // SettingsScreen.langBtn: LanguageSelectUI.
                if m_click(fe.settings.as_ref(), &format!("{SETTINGS}/Panel/Buttons/LanguageButton/Button")) {
                    next = Some(Screen::Language);
                }
                // SettingsScreen's Extras button: ExtraSettingsUI (everything is unlocked here).
                if m_click(fe.settings.as_ref(), &format!("{SETTINGS}/Panel/Buttons/ExtraSettingsButton/Button")) {
                    next = Some(Screen::Extras);
                }
                if m_click(fe.settings.as_ref(), &format!("{SETTINGS}/Panel/Buttons/BackupButton/Button")) {
                    self.account_ui.open(&fe.root);
                }
                if m_click(fe.settings.as_ref(), &format!("{SETTINGS}/Panel/Buttons/ProfileButton/Button")) {
                    next = Some(Screen::Menu(MenuPage::Profile));
                }
                if back {
                    next = Some(fe.settings_from);
                }
            }
            Screen::Hotkeys => {
                let mut back = back;
                if let Some(m) = fe.hotkeys.as_mut() {
                    // Waiting for a key: the next one pressed is bound; Escape cancels.
                    if let Some(a) = fe.rebinding.clone() {
                        back = false;
                        if is_key_pressed(KeyCode::Escape) {
                            fe.rebinding = None;
                        } else if crate::controller::rebind(&fe.root, &a) {
                            fe.rebinding = None;
                        } else if let Some(k) = crate::keybinds::any_pressed() {
                            fe.binds.set(&a, k);
                            fe.rebinding = None;
                            fe.hotkey_msg = Some(get_time());
                            out = Some(FrontAction::Hotkeys(fe.binds.clone()));
                        }
                    }
                    use crate::keybinds as kb;
                    let mut rows: Vec<(String, String, &str)> = kb::TOWER_DEFAULTS
                        .iter()
                        .map(|(t, _)| (format!("tower:{t}"), loc.get(*t).cloned().unwrap_or_else(|| crate::spaced(t)), "TopGroup/MonkeyContent"))
                        .collect();
                    for (list, col) in [
                        (&kb::MONKEYS_EXTRA[..], "TopGroup/MonkeyContent"),
                        (&kb::GAMEPLAY[..], "TopGroup/GameplayContent"),
                        (&kb::SANDBOX[..], "TopGroup/SandboxContent"),
                        (&kb::GAMEPLAY_ADVANCED[..], "AdvancedHotkeys/GameplayAdvanced"),
                        (&kb::SANDBOX_ADVANCED[..], "AdvancedHotkeys/SandboxAdvanced"),
                    ] {
                        rows.extend(list.iter().map(|(a, l, _)| (a.to_string(), loc.get(*l).cloned().unwrap_or_else(|| l.to_string()), col)));
                    }
                    for (a, label, col) in rows {
                        let r = format!("{HK_CONTENT}/{col}/{a}");
                        m.set_text(&format!("{r}/Text"), &label);
                        let waiting = fe.rebinding.as_deref() == Some(a.as_str());
                        let key = fe.binds.keys.get(&a).map_or("", |k| kb::key_name(*k));
                        let key = crate::controller::hotkey_text(&a, key);
                        m.set_text(&format!("{r}/Button/Text"), if waiting { "..." } else { &key });
                        m.set_active(&format!("{r}/BgSelected"), waiting);
                        if fe.rebinding.is_none() && m.clicked(&format!("{r}/Button")) {
                            fe.rebinding = Some(a.clone());
                        }
                    }
                    // Advanced Hotkeys: the collapsible panel's +/- shows or hides them.
                    let panel = format!("{HK_CONTENT}/CollapsiblePanel/ToggleButton");
                    if m.clicked(&panel) || m.clicked(&format!("{panel}/Hit")) {
                        fe.hk_advanced = !fe.hk_advanced;
                    }
                    m.set_active(&format!("{HK_CONTENT}/AdvancedHotkeys"), fe.hk_advanced);
                    m.set_active(&format!("{panel}/CloseIcon"), fe.hk_advanced);
                    m.set_active(&format!("{panel}/OpenIcon"), !fe.hk_advanced);
                    // Cursor size slider: pixel size, shown relative to the game's Normal cursor.
                    let sl = format!("{HK_CONTENT}/TopGroup/SandboxContent/Cursor/Bg /CursorSlider");
                    if !is_mouse_button_down(MouseButton::Left) {
                        fe.drag = None;
                    }
                    if let Some(t) = drag_slider(m, &format!("{sl}/Slider"), 3, &mut fe.drag) {
                        // Snap to the default near it.
                        let def = (CURSOR_PX.2 - CURSOR_PX.0) / (CURSOR_PX.1 - CURSOR_PX.0);
                        let t = if (t - def).abs() < 0.03 { def } else { t };
                        if t != fe.sliders[3] {
                            fe.sliders[3] = t;
                            out = Some(FrontAction::CursorScale(CURSOR_PX.0 + t * (CURSOR_PX.1 - CURSOR_PX.0)));
                        }
                    }
                    crate::menus::set_slider(m, &format!("{sl}/Slider"), fe.sliders[3]);
                    let px = CURSOR_PX.0 + fe.sliders[3] * (CURSOR_PX.1 - CURSOR_PX.0);
                    m.set_text(&format!("{sl}/PercentText"), &format!("{}%", (px / CURSOR_PX.2 * 100.0).round()));
                    fe.cursor_tick = m.rect(&format!("{sl}/Slider/Handle Slide Area"));
                    if m.clicked(&format!("{HOTKEYS}/RestoreBtn")) {
                        fe.binds = kb::Keybinds::defaults();
                        crate::controller::restore_buttons(&fe.root);
                        out = Some(FrontAction::Hotkeys(fe.binds.clone()));
                    }
                    let wheel = crate::hud::wheel_notches();
                    if wheel != 0.0 {
                        fe.hk_scroll = (fe.hk_scroll - wheel * 150.0).clamp(0.0, if fe.hk_advanced { 7000.0 } else { 4200.0 });
                    }
                    if let Some(c) = m.find_mut(HK_CONTENT) {
                        c.rt.pos.y = fe.hk_scroll;
                    }
                    let msg_panel = format!("{HOTKEYS}/MessagePanel");
                    if let Some(began) = fe.hotkey_msg {
                        m.set_active(&msg_panel, true);
                        if apply_animation(m, &fe.hotkeys_runtime, "MessageSlideUp", "MessageSlideUp", Some((get_time() - began) as f32)) {
                            fe.hotkey_msg = None;
                            m.set_active(&msg_panel, false);
                        }
                    } else {
                        m.set_active(&msg_panel, false);
                    }
                }
                if back {
                    fe.hotkey_msg = None;
                    next = Some(Screen::Settings);
                }
            }
            Screen::Language => {
                // LanguageSelectButton.SwitchLanguage: another language is saved and applied.
                if let Some(m) = fe.language.as_mut() {
                    let active = crate::lang::active().id;
                    if let Some(l) = crate::lang::LANGUAGES.iter().find(|l| m.clicked(&format!("{LANG_BUTTONS}/{}", l.name)))
                        && l.id != active {
                            out = Some(FrontAction::Language(l.id));
                        }
                    // The selected button follows the active language (LanguageSelectButton.SetSelected).
                    let chosen = if let Some(FrontAction::Language(id)) = out { id } else { active };
                    for l in crate::lang::LANGUAGES.iter() {
                        let b = format!("{LANG_BUTTONS}/{}", l.name);
                        m.set_active(&format!("{b}/SelectedImage"), l.id == chosen);
                        m.set_sprite(&b, Some(if l.id == chosen { "GreenBtnLong" } else { "BlueBtnLong" }));
                    }
                }
                if back {
                    next = Some(Screen::Settings);
                }
            }
            Screen::Extras => {
                if let Some(m) = fe.extras.as_mut()
                    && extras_update(m, &mut fe.adv, &mut fe.extras_scroll, s) {
                        out = Some(FrontAction::Advanced(fe.adv.clone()));
                    }
                if back {
                    next = Some(Screen::Settings);
                }
            }
            Screen::Advanced => {
                // Back with a dropdown's list open only closes the list.
                let mut back = back;
                if back && fe.adv_dropdown.take().is_some() {
                    back = false;
                }
                if let Some(m) = fe.advanced.as_mut() {
                    let l = |k: &str, or: &str| loc.get(k).cloned().unwrap_or_else(|| or.to_string());
                    let mut changed = false;
                    if !is_mouse_button_down(MouseButton::Left) {
                        fe.drag = None;
                    }
                    let c = ACC_CONTENT;
                    // An open dropdown list takes the next click (TMP_Dropdown's blocker): an
                    // option picks it, anywhere else only closes the list. Only a pick changes
                    // the setting (a Window Size pick resizes the window).
                    let mut list_click = false;
                    if let Some(row) = fe.adv_dropdown
                        && is_mouse_button_pressed(MouseButton::Left) && !crate::uitree::input_blocked() {
                            let (mx, my) = mouse_position();
                            let n = match fe.adv.rows().get(row) { Some(crate::advanced::Row::Dropdown(_, _, o, _)) => o.len(), _ => 0 };
                            if let Some(k) = (0..n).find(|k| m.rect(&format!("{c}/{ADV_LIST}/Viewport/Content/Option{k}")).is_some_and(|r| r.contains(vec2(mx, my)))) {
                                fe.adv.pick(row, k);
                                changed = true;
                            }
                            fe.adv_dropdown = None;
                            list_click = true;
                        }
                    let mut sections_changed=list_click;
                    for i in 0..ADV_LAYOUT.len(){
                        if !list_click && m.clicked(&format!("{ADV_BOX}/Section{i}")){
                            if i!=fe.adv_section{fe.adv_scroll=0.0;}
                            fe.adv_section=i;
                            fe.drag=None;sections_changed=true;fe.adv_dropdown=None;
                        }
                    }
                    advanced_sections(m,fe.adv_section,&fe.adv.rows());
                    // Skip row input on the layout-changing click: its old bounds belong to
                    // the previous arrangement, and must not receive the same click.
                    // The original's options.
                    m.set_text(&format!("{c}/AccessibilityTitle/Title"), &l("Accessibility", "Accessibility"));
                    for (row, title, desc, slot) in [("EffectsScale/FxSlider", "EffectsScale", "EffectsScaleDescription", 0usize),
                        ("Stereo/StereoSlider", "Stereoscopic", "StereoscopicDescription", 1)] {
                        let r = format!("{c}/{row}");
                        m.set_text(&format!("{r}/Title"), &l(title, title));
                        let dpath = if slot == 0 { "EffectsScale/FxDescription/Text" } else { "Stereo/StereoDescription/Text" };
                        m.set_text(&format!("{c}/{dpath}"), &l(desc, ""));
                        let sl = format!("{r}/Slider");
                        if let Some(t) = (!sections_changed).then(||drag_slider(m, &sl, 40 + slot, &mut fe.drag)).flatten() {
                            *(if slot == 0 { &mut fe.adv.effects_scale } else { &mut fe.adv.stereo }) = (t * 20.0).round() / 20.0;
                            changed = true;
                        }
                        let v = if slot == 0 { fe.adv.effects_scale } else { fe.adv.stereo };
                        crate::menus::set_slider(m, &sl, v);
                        m.set_text(&format!("{r}/PercentText"), &format!("{}%", (v * 100.0).round()));
                    }
                    m.set_text(&format!("{c}/RangeCircles/Textures/Title"), &l("AccessibilityRangeCircle", "Tower Range Circle"));
                    for (k, (name, key)) in RANGE_CIRCLES.iter().enumerate() {
                        let b = format!("{c}/RangeCircles/Textures/OptionsGroup/{name}");
                        m.set_text(&format!("{b}/Text"), &l(key, name));
                        m.set_active(&format!("{b}/SelectedIcon"), fe.adv.range_circle as usize == k);
                        if !sections_changed && m.clicked(&b) {
                            fe.adv.range_circle = k as u8;
                            changed = true;
                        }
                    }
                    for (k, (row, group)) in ACC_TOGGLES.iter().enumerate() {
                        let anim = format!("{c}/{row}/{group}/Anim");
                        let (key, or) = [("AmbientMapEffects", "Ambient Map Effects"), ("TowerPlacementSnapping", "Tower Placement Snapping"),
                            ("NumericalAbilityTimers", "Numerical Ability Timers"), ("CashSpentTracker", "Cash Spent Tracker")][k];
                        m.set_text(&format!("{anim}/TxtOn"), &l(key, or));
                        let on = [&mut fe.adv.ambient_fx, &mut fe.adv.tower_snapping, &mut fe.adv.numerical_timers, &mut fe.adv.cash_spent];
                        let v = on.into_iter().nth(k).unwrap();
                        if !sections_changed && m.clicked(&format!("{anim}/HitBox")) {
                            *v = !*v;
                            changed = true;
                        }
                        advanced_toggle(m, &anim, *v);
                    }
                    m.set_text(&format!("{c}/CashSpent/Description/Text"), &l("CashSpentTrackerInfo", "Display overall cash spent in-game"));
                    // Ours.
                    for (i, row) in fe.adv.rows().iter().enumerate() {
                        let r = format!("{c}/Ours{i}");
                        match row {
                            crate::advanced::Row::Toggle(label, on, desc) => {
                                let anim = format!("{r}/ToggleGroup/Anim");
                                m.set_text(&format!("{anim}/TxtOn"), &crate::lang::ours(label));
                                m.set_text(&format!("{r}/Description/Text"), &crate::lang::ours(desc));
                                let clicked=!sections_changed && m.clicked(&format!("{anim}/HitBox"));
                                if clicked {fe.adv.toggle(i);changed=true;}
                                advanced_toggle(m,&anim,*on ^ clicked);
                            }
                            // Stepped sliders snap to their stops.
                            crate::advanced::Row::Slider(label, t, value, _, desc) => {
                                m.set_text(&format!("{r}/FxSlider/Title"), &crate::lang::ours(label));
                                m.set_text(&format!("{r}/FxDescription/Text"), &crate::lang::ours(desc));
                                let sl = format!("{r}/FxSlider/Slider");
                                if let Some(nt) = (!sections_changed).then(||drag_slider(m, &sl, 10 + i, &mut fe.drag)).flatten() {
                                    fe.adv.slide(i, nt);
                                    changed = true;
                                }
                                crate::menus::set_slider(m, &sl, *t);
                                m.set_text(&format!("{r}/FxSlider/PercentText"), &crate::lang::ours(value));
                            }
                            // The dropdown shows its option; a click opens its list.
                            crate::advanced::Row::Dropdown(label, k, options, desc) => {
                                let anim = format!("{r}/ToggleGroup/Anim");
                                m.set_text(&format!("{anim}/TxtOn"), &crate::lang::ours(label));
                                m.set_text_color(&format!("{anim}/TxtOn"), WHITE);
                                m.set_text(&format!("{r}/Description/Text"), &crate::lang::ours(desc));
                                let dd = format!("{r}/ToggleGroup/Dropdown");
                                m.set_text(&format!("{dd}/Text"), &options.get(*k).map_or(String::new(), |s| crate::lang::ours(s)));
                                if !sections_changed && m.clicked(&dd) {
                                    fe.adv_dropdown = Some(i);
                                }
                            }
                        }
                    }
                    // ScrollRect: the mouse wheel moves the rows (scrollSensitivity 150), with
                    // the scrollbar's handle following.
                    let limit = scroll_limit(m, ACC_VIEW, ACC_CONTENT, s);
                    // (An open list's blocker keeps the wheel from the rows.)
                    let wheel = if fe.adv_dropdown.is_some() { 0.0 } else { crate::hud::wheel_notches() };
                    // (Screenshots: RRBTD6_ADVANCED_SCROLL=<units> scrolls the rows down.)
                    let test_scroll = std::env::var_os("RRBTD6_AUTOTEST").and(std::env::var("RRBTD6_ADVANCED_SCROLL").ok()).and_then(|v| v.parse::<f32>().ok());
                    fe.adv_scroll = test_scroll.unwrap_or(fe.adv_scroll - wheel * 150.0).clamp(0.0, limit);
                    if let Some(cn) = m.find_mut(ACC_CONTENT) {
                        cn.rt.pos.y = fe.adv_scroll;
                    }
                    let view_h = m.rect(ACC_VIEW).map_or(1.0, |r| r.h / s);
                    let size = (view_h / (view_h + limit).max(1.0)).clamp(0.1, 1.0);
                    let top = 1.0 - if limit > 0.0 { fe.adv_scroll / limit } else { 0.0 } * (1.0 - size);
                    if let Some(h) = m.find_mut(&format!("{ACC}/Panel/Scroll/Scrollbar/Sliding Area/Handle")) {
                        h.rt.amin = vec2(0.0, top - size);
                        h.rt.amax = vec2(1.0, top);
                    }
                    advanced_dropdown_list(m, &fe.adv.rows(), fe.adv_dropdown.filter(|i| advanced_row_section(&format!("Ours{i}"),&fe.adv.rows()).0==fe.adv_section));
                    if !sections_changed && m.clicked(&format!("{ACC}/Panel/OkBtn")) {
                        fe.back_requested = true;
                    }
                    if changed {
                        out = Some(FrontAction::Advanced(fe.adv.clone()));
                    }
                }
                if back {
                    next = Some(Screen::Settings);
                }
            }
            Screen::Modes => {
                if let Some(m) = fe.modes.as_mut() {
                    let d = DIFFICULTIES[fe.difficulty];
                    for (k, name) in DIFFICULTIES.iter().enumerate() {
                        m.set_active(&format!("{MODES}/{name}Modes"), k == fe.difficulty);
                    }
                    m.set_text(&format!("{MODES}/MapInfo/DifficultyText"), &loc.get(d).map(String::as_str).unwrap_or(d).to_uppercase());
                    m.set_text(&format!("{MODES}/HardModes/Clicks/LockedState/Mode"), loc.get("Mode Clicks").map(String::as_str).unwrap_or("CHIMPS"));
                    let desc = loc.get(&format!("{d} Description")).cloned().unwrap_or_default();
                    m.set_text(&format!("{MODES}/DifficultyInfo/DifficultyDescription"), &desc);
                    m.set_sprite(&format!("{MODES}/MapInfo/DifficultyImage"), Some(["MedalBronze", "MedalSilver", "MedalGold"][fe.difficulty]));
                    if let Some((entry,_))=fe.list.get(fe.map){
                        let rewards_title=loc.get("Rewards").map(String::as_str).unwrap_or("REWARDS:");
                        for (button,mode) in MODE_BUTTONS[fe.difficulty]{
                            let btn=format!("{MODES}/{d}Modes/{button}");
                            account_preview::bind_mode_button(m,&btn,&entry.id,entry.difficulty as u32,d,button,mode,fe.coop_setup,rewards_title);
                        }
                    }
                    if !fe.custom_modes.is_empty(){
                        if m.clicked(&format!("{MODES}/CustomPrev")){fe.custom_mode=(fe.custom_mode+fe.custom_modes.len()-1)%fe.custom_modes.len();}
                        if m.clicked(&format!("{MODES}/CustomNext")){fe.custom_mode=(fe.custom_mode+1)%fe.custom_modes.len();}
                        let custom=&fe.custom_modes[fe.custom_mode];
                        m.set_text(&format!("{MODES}/CustomPlay/Text"),&format!("Play {custom}"));
                        if m.clicked(&format!("{MODES}/CustomPlay"))&& let Some((_,map))=fe.list.get(fe.map){out=Some(FrontAction::Play{map:map.clone(),mode:custom.clone()});}
                    }
                    for (button, mode) in MODE_BUTTONS[fe.difficulty] {
                        if m.clicked(&format!("{MODES}/{d}Modes/{button}"))
                            && let Some((_, map)) = fe.list.get(fe.map) {
                                out = Some(FrontAction::Play { map: map.clone(), mode: mode.to_string() });
                            }
                    }
                }
                if back {
                    next = Some(Screen::Difficulty);
                }
            }
        }
        if back && fe.game_options_root==Some(fe.screen) && options_can_close {
            fe.game_options_root=None;fe.backdrop=None;
            next=None;out=Some(FrontAction::ReturnToPause);
        }
        // Not in BTD6 (DEVIATIONS.md): the store, and buttons that would buy something, open
        // the support popup instead.
        if !support {
            let store = Screen::Menu(MenuPage::Store);
            let mut purchase = fe.screen == store || next == Some(store);
            if fe.screen != Screen::Main {
                purchase |= ["CashInfo/MoreBtn", "Knowledge/MorePointsBtn"].iter().any(|p| m_click(fe.fore.as_ref(), &format!("{FORE}/{p}")));
            }
            if let Screen::Menu(page) = fe.screen {
                let buttons: &[&str] = match page {
                    // (The Powers' own buy button spends Monkey Money; Trophy Store items are owned.)
                    MenuPage::Powers => &["Canvas/PowersSelectScreen/SafeArea/IapPackButton"],
                    _ => &[],
                };
                purchase |= buttons.iter().any(|p| m_click(fe.pages.get(&page).map(|m| &m.node), p));
            }
            if purchase {
                self.open_support();
            }
        }
        if let Some(index) = browse { self.menus.open_upgrades(index); }
        if let Some(fore)=fe.fore.as_mut(){
            for (name,hidden,on) in [("DoubleCashMode",fe.adv.hide_double_cash,fe.adv.double_cash_enabled),
                ("FastTrackMode",fe.adv.hide_fast_track,fe.adv.fast_track_enabled)]{
                let path=format!("{FORE}/ExtraSettings/{name}");
                fore.set_active(&path,!hidden);fore.set_active(&format!("{path}/Tick"),on);
                if !hidden && fore.clicked(&path){
                    match name{"DoubleCashMode"=>fe.adv.double_cash_enabled= !on,_=>fe.adv.fast_track_enabled= !on}
                    out=Some(FrontAction::Advanced(fe.adv.clone()));
                }
            }
            // 58.0's all-mods switch (ShowModsToggle: shown with CanSeeMods, ticked while AllModsOn;
            // OnModsChanged flips it): every mod stops applying, each mod's own state is kept.
            let path=format!("{FORE}/ExtraSettings/Mods");
            fore.set_active(&path,fe.adv.show_mods);fore.set_active(&format!("{path}/Tick"),!fe.adv.all_mods_off);
            if fe.adv.show_mods && fore.clicked(&path){fe.adv.all_mods_off=!fe.adv.all_mods_off;out=Some(FrontAction::Advanced(fe.adv.clone()));}
            fore.set_active(&format!("{FORE}/ExtraSettings/SocialSeasonPerks"),false);
        }
        if std::env::var_os("RRBTD6_TIMING").is_some()&&ui_background.elapsed().as_millis()>5 {eprintln!("ui-phase: background/bind {:.3} ms",ui_background.elapsed().as_secs_f64()*1000.0);}
        let ui_warm=std::time::Instant::now();
        if std::mem::take(&mut fe.mod_ui_dirty){fe.pages.retain(|page,_|matches!(page,MenuPage::Mods|MenuPage::CoopLobby));}
        if let Screen::Menu(page)=fe.screen&& let Some(page)=fe.pages.get_mut(&page){page.warm(&mut self.sprites);}
        if std::env::var_os("RRBTD6_TIMING").is_some()&&ui_warm.elapsed().as_millis()>5 {eprintln!("ui-phase: warm {:.3} ms",ui_warm.elapsed().as_secs_f64()*1000.0);}
        // Sandbox has no saves, so starting one never asks about the map's saved game.
        if let Some(FrontAction::Play{map,mode})=out.as_ref().filter(|a|!matches!(a,FrontAction::Play{mode,..} if mode.ends_with("Sandbox")))
            && let Some((entry,_))=fe.list.iter().find(|(_,key)|key==map){
                // ModeButton.ButtonClicked @0x180c07510: a map with a save (HasSavedMap, one per
                // map) asks "Overwrite save?" first; OverrideSavedGame @0x180c07af0 removes it
                // and starts the new game (main.rs removes it on Play).
                if crate::saved_games::summary(&fe.root,map).is_some(){
                    let t=|k:&str,d:&str|self.menus.loc.get(k).cloned().unwrap_or_else(||d.to_owned());
                    if fe.save_warning.open_overwrite(&fe.root,map.clone(),mode.clone(),&t("Overwrite save heading","Overwrite save?"),
                        &t("Overwrite save details","Playing a new game will replace your existing save game. Are you sure you want to continue?"),&t("Ok","Ok"),&t("Cancel","Cancel")){out=None;}
                }else if let Some(saved)=account_preview::saved_game(&entry.id)
                    && fe.save_warning.open(&fe.root,map.clone(),mode.clone(),&saved){out=None;}
            }
        let mut ctx = Ctx { sprites: &mut self.sprites, fonts: &self.fonts, scale: s, canvas_h: canvas.y, clip: None };
        let node = match fe.screen {
            Screen::Main => fe.main.as_mut(),
            Screen::Menu(page) => fe.pages.get_mut(&page).map(|p| &mut p.node),
            Screen::Maps => fe.maps.as_mut(),
            Screen::Heroes => fe.heroes_ui.as_mut(),
            Screen::Monkeys => fe.monkeys.as_mut(),
            Screen::Loading | Screen::Upgrades => None,
            Screen::Difficulty => fe.diff.as_mut(),
            Screen::Modes => fe.modes.as_mut(),
            Screen::Settings => fe.settings.as_mut(),
            Screen::Advanced => fe.advanced.as_mut(),
            Screen::Hotkeys => fe.hotkeys.as_mut(),
            Screen::Extras => fe.extras.as_mut(),
            Screen::Language => fe.language.as_mut(),
        };
        if let Some(n) = node {
            account_preview::bind(&fe.root,n);
            // CommonPanel flags are exported from the original scene, rather than hiding
            // the same currency / hero controls on every page. Friends and (Social Season) Perks
            // are removed (DEVIATIONS.md), so their buttons stay hidden.
            // (The main menu's tree is the runtime export, without the scene's CommonPanel: the game's
            // MainMenuUI CommonPanel shows Monkey Money (showMonkeyMoney 1) and nothing else.)
            let main_panel=crate::uitree::CommonPanel{heading:String::new(),money:true,buy_money:true,knowledge:false,buy_knowledge:false,back:false,change_hero:false,extras:false,mod_manager:false};
            let panel=n.common_panel().cloned().or_else(||(fe.screen==Screen::Main).then_some(main_panel));
            // (The Custom rules editor's map pick: the maps screen only chooses a map, no hero,
            // Double Cash / Fast Track or Mod Manager.)
            let editing=self.challenge_editor.is_open()||self.mod_editor.is_open()||(fe.screen==Screen::Maps&&fe.solo_custom.is_some());
            if let (Some(panel), Some(fore)) = (panel, fe.fore.as_mut()) {
                // CommonForegroundScreen: Monkey Money (showMonkeyMoney) and, under it, the Monkey
                // Knowledge points (showKnowledge: the Knowledge screens). No buying more with real
                // money (DEVIATIONS.md).
                for (path,on) in [("CashInfo",panel.money),("CashInfo/MoreBtn",false),
                    ("Knowledge",panel.knowledge),("Knowledge/MorePointsBtn",false),
                    // (The Custom rules editor covers the lobby: its own Done / Reset, no lobby Back
                    // or Change Hero over it.)
                    ("Back",panel.back&&!editing),("ButtonsLayoutGroup/ChangeHeroButton",panel.change_hero&&!editing),("Friends",false),
                    // 58.0's Mod Manager (showModManagerButton; the game also needs mods visible,
                    // Btd6Player.CanSeeMods): RustTD6's Mods page.
                    ("ButtonsLayoutGroup/ModManager",panel.mod_manager&&fe.adv.show_mods&&!editing),
                    // (Its pip: PipEventChecker event 8, a newer mod version the Mod Manager hasn't shown.)
                    ("ButtonsLayoutGroup/ModManager/ModManagerButton/UpdatePip",panel.mod_manager&&fe.adv.show_mods&&crate::mod_updates::unseen(&fe.root)),
                    ("ExtraSettings",panel.extras&&!editing),("ButtonsLayoutGroup/Perks",false),("Heading",!panel.heading.is_empty()&&!editing)] {
                    fore.set_active(&format!("{FORE}/{path}"),on);
                }
                fore.set_active(&format!("{FORE}/CashInfo/DEBUGBtn"),false);
                // Our Advanced screen is titled "Advanced Options", not "Accessibility and Advanced Options".
                let heading=if panel.heading=="AccessibilityAdvancedOptions"{"Advanced Options"}else{self.menus.loc.get(&panel.heading).map(String::as_str).unwrap_or(&panel.heading)};
                fore.set_text(&format!("{FORE}/Heading/Title"),heading);
            }
            if let Some((_,data,buttons,controller,clip))=fe.screen_motions.iter_mut().find(|(s,..)|*s==fe.screen){
                if fe.motion_pending{button_motion::warm_visible(n,ctx.sprites);}
                buttons.update(n);
                // (Paging sets MapGroup's AnimationIndex to 2, "Next", which no transition in its
                // controller reaches: MapSelectTransition.NextPage/PrevPage/ShowPage -> UpdateMaps(2, ..)
                // @0x18086ba90. The cards pop in only as the screen opens, index 0.)
                if std::mem::take(&mut fe.motion_snap){
                    apply_animation(n,data,controller,clip,None);
                    if fe.screen==Screen::Maps{apply_animation(n,data,"MapGroup","Open",None);}
                }
                if fe.motion_pending || fe.motion_began.is_some(){
                    let t=fe.motion_began.map(|start|(get_time()-start) as f32).unwrap_or(0.0);
                    let mut complete=apply_animation(n,data,controller,clip,Some(t));
                    if fe.screen==Screen::Monkeys{complete &= apply_animation(n,data,"MonkeyGroupAnimation","Open",Some(t));}
                    if fe.screen==Screen::Maps{complete &= apply_animation(n,data,"MapGroup","Open",Some(t));}
                    if complete && !fe.motion_pending{fe.motion_began=None;}
                }
            }
            draw_tree(n, full, &mut ctx);
            if fe.motion_pending{fe.motion_pending=false;fe.motion_began=Some(get_time());}
            // RRBTD6_DUMP_RECTS=<depth>: print the laid-out screen rects (layout debugging).
            if let Some(d) = std::env::var("RRBTD6_DUMP_RECTS").ok().and_then(|v| v.parse::<usize>().ok()) {
                fn walk(n: &Node, path: &str, depth: usize, max: usize) {
                    if !n.active || depth > max {
                        return;
                    }
                    let p = format!("{path}/{}", n.name);
                    eprintln!("rect {p} {:.0} {:.0} {:.0}x{:.0}", n.screen.x, n.screen.y, n.screen.w, n.screen.h);
                    for c in &n.children {
                        walk(c, &p, depth + 1, max);
                    }
                }
                walk(n, "", 0, d);
            }
        }
            if let Screen::Menu(page)=fe.screen&& let Some(page)=fe.pages.get_mut(&page){page.presented();}
        // Hotkeys: a tick under the cursor slider at the game's Normal size.
        if let (Screen::Hotkeys, Some(r)) = (fe.screen, fe.cursor_tick) {
            let def = (CURSOR_PX.2 - CURSOR_PX.0) / (CURSOR_PX.1 - CURSOR_PX.0);
            let x = r.x + r.w * def;
            draw_rectangle(x - 3.0 * s, r.y + r.h * 0.78, 6.0 * s, r.h * 0.3, Color::new(1.0, 1.0, 1.0, 0.9));
        }
        if let Some(f)=fe.fore.as_mut(){
            let hero=fe.selected_hero.as_deref().or_else(||fe.heroes.first().map(|h|h.id.as_str()));
            let icon=hero.and_then(|id|selected_skin(&fe.hero_data,&fe.hero_skins,id)["icon"].as_str()).map(|s|s.strip_suffix(".png").unwrap_or(s));
            {
                let btn = "ButtonsLayoutGroup/ChangeHeroButton";
                f.set_sprite(&format!("{FORE}/{btn}/HeroIcon"),icon);
                f.set_active(&format!("{FORE}/{btn}/HeroIcon"),icon.is_some());
                f.set_active(&format!("{FORE}/{btn}/NoHeroIcon"),icon.is_none());
            }
        }
        if let Some(f) = fe.fore.as_mut() {
            account_preview::bind(&fe.root,f);
            draw_tree(f, full, &mut ctx);
        }
        if std::env::var_os("RRBTD6_AUTOTEST").is_some(){
            static PREVIEW:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
            if let Ok(id)=std::env::var("RRBTD6_SAVE_WARNING")
                && let Some(saved)=account_preview::saved_game(&id)
                    && !PREVIEW.swap(true,std::sync::atomic::Ordering::Relaxed){
                        fe.save_warning.open(&fe.root,fe.list.get(fe.map).map(|(_,key)|key.clone()).unwrap_or_default(),"Medium".into(),&saved);
                    }
        }
        match fe.save_warning.draw(full,&mut ctx){
            Some(save_warning::Outcome::Play(map,_)) if map==CUSTOM_OVERWRITE=>{fe.solo_custom=None;out=fe.solo_pending.take().map(FrontAction::PlayCustom)}
            Some(save_warning::Outcome::Play(map,mode))=>out=Some(FrontAction::Play{map,mode}),
            Some(save_warning::Outcome::ContinueMods(map,saved))=>out=Some(FrontAction::Continue{map,mods:Some(saved)}),
            Some(save_warning::Outcome::StartFresh(key))=>{crate::saved_games::set_aside(&fe.root,&key);}
            None=>{}
        }
        // Our first-run welcome (DEVIATIONS.md), on the home screen.
        if fe.screen == Screen::Main && fe.main.is_some() { self.welcome.maybe_open(&fe.root); }
        if self.welcome.is_welcome() && self.welcome.draw(full, &mut ctx) { self.welcome.finish(&fe.root); }
        else if !self.welcome.is_welcome() { self.welcome.draw(full, &mut ctx); }
        if let Some(choice) = self.coop_mods.draw(full, &mut ctx) { self.coop_mods_choice = Some(choice); }
        // The last co-op match can be rejoined (after closing the game): asked once on the home
        // screen, after the welcome.
        self.rejoin.update_offer(can_rejoin,fe.screen == Screen::Main && fe.main.is_some() && !self.welcome.is_open());
        if self.rejoin.draw(full, &mut ctx) == Some(crate::rejoin_popup::RejoinChoice::Rejoin) { fe.rejoining = fe.coop_rejoin(); }
        // MainMenu.CheckRankUp: a rank owed shows its Level Up on the home screen, one per visit.
        self.menus.level_up.home(fe.screen == Screen::Main && fe.main.is_some() && !self.welcome.is_open() && !self.rejoin.is_open());
        self.menus.level_up.draw(full, &mut ctx);
        // The single-player Custom match: the maps screen's button opens the rules editor with
        // the setup so far (its map button / Custom Map button choose the map, then it comes back).
        if std::mem::take(&mut fe.solo_open)
            && let Some(sc) = fe.solo_custom.as_ref() {
                let label = match crate::custom_maps::code_of(&sc.map) {
                    Some(code) => format!("Custom Map {code}"),
                    None => fe.list.iter().find(|(_, key)| *key == sc.map).map(|(e, _)| self.menus.loc.get(&e.id).cloned().unwrap_or_else(|| crate::spaced(&e.id))).unwrap_or_default(),
                };
                self.challenge_editor.set_map_label(&label);
                self.challenge_editor.set_map_key(&sc.map);
                self.challenge_editor.set_map_sprite(fe.list.iter().find(|(_, key)| *key == sc.map).and_then(|(e, _)| e.sprite.as_deref()));
                let mods = crate::challenge_editor::mod_entries(&fe.root, None);
                self.challenge_editor.open(sc.rules.clone(), false, "Medium", "Standard", self.challenge_towers.clone(), mods, sc.mods.clone());
            }
        if self.challenge_editor.is_open() { self.challenge_editor.set_backdrop(fe.backdrop.as_ref().map(|b| b.2.clone())); }
        let editor_closed = self.challenge_editor.draw(full, &mut ctx);
        // A preset applied a map (the editor shows the host's setup only): the match's map is
        // set as its own buttons would, when the map exists here.
        if let Some(key) = self.challenge_editor.take_map_change() {
            let known = fe.list.iter().any(|(_, k)| *k == key) || crate::custom_maps::code_of(&key).is_some_and(|c| crate::custom_maps::folder(&fe.root).join(format!("{c}.json")).exists());
            if known {
                let label = match crate::custom_maps::code_of(&key) {
                    Some(code) => format!("Custom Map {code}"),
                    None => fe.list.iter().find(|(_, k)| *k == key).map(|(e, _)| self.menus.loc.get(&e.id).cloned().unwrap_or_else(|| crate::spaced(&e.id))).unwrap_or_default(),
                };
                self.challenge_editor.set_map_label(&label);
                self.challenge_editor.set_map_sprite(fe.list.iter().find(|(_, k)| *k == key).and_then(|(e, _)| e.sprite.as_deref()));
                if let Some(sc) = fe.solo_custom.as_mut() {
                    sc.map = key;
                } else if fe.net.host && fe.net.room.is_some() {
                    let settings = fe.pages.get(&MenuPage::CoopLobby).map(|p| p.coop_settings(key.clone())).unwrap_or(rrbtd6_coop::Settings { map: key.clone(), ..Default::default() });
                    fe.net.host_or_update(&fe.root, settings);
                }
            }
        }
        match editor_closed {
            Some(crate::challenge_editor::Closed::Done(rules, mods)) if fe.solo_custom.is_some() => {
                // Done: back to the Custom Match screen with the setup kept.
                if let Some(sc) = fe.solo_custom.as_mut() { sc.rules = rules; sc.mods = mods; }
                next = Some(Screen::Difficulty);
            }
            Some(crate::challenge_editor::Closed::Map { rules, mods, custom }) if fe.solo_custom.is_some() => {
                if let Some(sc) = fe.solo_custom.as_mut() { sc.rules = rules; sc.mods = mods; }
                // (Custom Map: the Content Browser's Maps tab; else the maps screen itself picks.)
                if custom { fe.mods_room = false; fe.mods_entry = 1; fe.mods_from = Some(Screen::Maps); next = Some(Screen::Menu(MenuPage::Mods)); } else { next = Some(Screen::Maps); }
            }
            Some(crate::challenge_editor::Closed::Cancel) if fe.solo_custom.is_some() => { next = Some(Screen::Difficulty); }
            Some(crate::challenge_editor::Closed::Done(rules, mods)) => { self.challenge_done = Some((rules, mods)); }
            Some(crate::challenge_editor::Closed::Map { rules, mods, custom }) => { self.challenge_done = Some((rules, mods)); self.coop_map_request = Some(custom); }
            _ => {}
        }
        // The Mods page's Create Mod / Edit Mod: RustTD6's Mod Editor over it; closing it shows
        // the page again with what the import made of the mod.
        if let Some(path) = fe.pages.get_mut(&MenuPage::Mods).and_then(|p| p.mods.as_mut()).and_then(|m| m.take_editor_request())
            && self.mod_editor.available() { self.mod_editor.open(path.as_deref()); }
        // The Content Browser's Maps tab: a map picked and downloaded goes to the difficulty and mode
        // choice as a built-in map does (MapPanel.OpenPlayScene), on its custommap key.
        if let Some(code) = fe.pages.get_mut(&MenuPage::Mods).and_then(|p| p.mods.as_mut()).and_then(|m| m.take_map_request()) {
            let key = format!("{}{}", crate::custom_maps::KEY_PREFIX, code.to_ascii_lowercase());
            if fe.solo_custom.is_some() {
                // The Custom match's map: back to its rules on the maps screen.
                if let Some(sc) = fe.solo_custom.as_mut() { sc.map = key.clone(); }
                fe.solo_open = true;
                next = Some(Screen::Maps);
            } else if std::mem::take(&mut fe.coop_custom_pick) {
                // The Custom rules lobby's map: the room's, for everyone (peers fetch it by code). It stays out of the map list.
                let settings = fe.pages.get(&MenuPage::CoopLobby).map(|p| p.coop_settings(key.clone())).unwrap_or(rrbtd6_coop::Settings { map: key.clone(), ..Default::default() });
                fe.coop_setup = true;
                fe.net.host_or_update(&fe.root, settings);
                next = Some(Screen::Menu(MenuPage::CoopLobby));
            } else {
            if let Some(at) = fe.custom_map.take() && at < fe.list.len() { fe.list.remove(at); }
            fe.list.push((MapEntry { id: key.clone(), difficulty: 0, sprite: None }, key));
            fe.custom_map = Some(fe.list.len() - 1);
            fe.map = fe.list.len() - 1;
            next = Some(Screen::Difficulty);
            }
        }
        // The Content Browser's Challenges tab: Play.
        if let Some(planned) = fe.pages.get_mut(&MenuPage::Mods).and_then(|p| p.mods.as_mut()).and_then(|m| m.take_play_request()) {
            out = Some(FrontAction::PlayChallenge(planned));
        }
        match self.mod_editor.draw(full, &mut ctx) {
            Some(crate::mod_editor::Closed::Done) => {
                if let Some(page) = fe.pages.get_mut(&MenuPage::Mods) && let Some(m) = page.mods.as_mut() { m.reopen(&mut page.node); }
            }
            Some(crate::mod_editor::Closed::Deleted(ids)) => {
                if let Some(page) = fe.pages.get_mut(&MenuPage::Mods) && let Some(m) = page.mods.as_mut() { m.drop_deleted(&ids, &mut page.node); }
            }
            None => {}
        }
        // A rejoin that can't get back in says why (YouWereRemoved, or the host has gone).
        if fe.rejoining {
            if fe.net.error {
                let title = self.menus.loc.get("ErrorRejoining").cloned().unwrap_or_else(|| "An error occurred while rejoining".into());
                self.welcome.show(&title, &fe.net.status.clone());
                fe.rejoining = false;
            } else if fe.net.running || fe.net.prepared.is_some() {
                fe.rejoining = false;
            }
        }
        // Whether a popup is still open now: one closed this frame (Start New) unblocks.
        crate::uitree::block_input(crate::shader_guard::dialog_open()||self.support_open()||fe.save_warning.is_open()||self.welcome.is_open()||self.coop_mods.is_open()||self.rejoin.is_open()||self.menus.level_up.is_open()||self.challenge_editor.is_open()||self.mod_editor.is_open());
        if let Some(choice) = self.draw_support(full, canvas.y, s) {
            // The store itself can't be used, so either way it closes.
            if matches!(choice, crate::support_popup::SupportChoice::Webstore) {
                crate::support_popup::open_webstore();
            }
            if matches!(choice, crate::support_popup::SupportChoice::Home) || fe.screen == Screen::Menu(MenuPage::Store) {
                next = Some(Screen::Main);
            }
        }
        if !support && fe.screen!=Screen::Main && fe.fore.as_ref().is_some_and(|f|f.clicked(&format!("{FORE}/ButtonsLayoutGroup/ChangeHeroButton"))) {
            fe.hero_from=fe.screen;next=Some(Screen::Heroes);
        }
        // CommonForegroundScreen.ModManagerButtonClicked opens the game's Mod Manager; ours is the
        // Mods page, and Back returns here.
        if !support && !matches!(fe.screen,Screen::Main|Screen::Menu(MenuPage::Mods)) && fe.fore.as_ref().is_some_and(|f|f.clicked(&format!("{FORE}/ButtonsLayoutGroup/ModManager/ModManagerButton"))) {
            fe.mods_room=false;fe.mods_entry=0;fe.mods_from=Some(fe.screen);next=Some(Screen::Menu(MenuPage::Mods));
        }
        // Back from a custom map's difficulty returns to the Content Browser; leaving the choice drops its entry.
        // Backing out of the Custom Map browser (to the lobby) leaves the lobby's map as it was.
        if fe.coop_custom_pick && next.is_some() && next != Some(Screen::Menu(MenuPage::Mods)) { fe.coop_custom_pick = false; }
        // The Custom match being set up lives on the maps screen (and its Custom Map browser).
        if fe.solo_custom.is_some() && next.is_some_and(|n| !matches!(n, Screen::Maps | Screen::Difficulty | Screen::Menu(MenuPage::Mods))) { fe.solo_custom = None; }
        if fe.custom_map.is_some() && fe.screen == Screen::Difficulty && next == Some(Screen::Maps) {
            fe.mods_room = false; fe.mods_entry = 1; fe.mods_from = None;
            next = Some(Screen::Menu(MenuPage::Mods));
        }
        if let (Some(at), Some(n)) = (fe.custom_map, next)
            && !matches!(n, Screen::Difficulty | Screen::Modes) {
                if at < fe.list.len() { fe.list.remove(at); }
                if fe.map >= fe.list.len() || fe.map == at { fe.map = 0; }
                fe.custom_map = None;
            }
        if let Some(n) = next {
            // A click opening another screen is MenuManager.OpenMenu: its buttonClick2Sound (not
            // for Back, nor screens changing on their own).
            if !back && n != fe.screen && is_mouse_button_pressed(MouseButton::Left) && !crate::uitree::input_blocked() {
                crate::ui_sound::play("MenuManager.buttonClick2Sound", 1.0, "MenuManager.OpenMenu");
            }
            if let Screen::Menu(page)=n&& let Some(p)=fe.pages.get_mut(&page){if page==MenuPage::Mods{p.set_mods_entry(if fe.mods_room{0}else{fe.mods_entry});}p.reopen();}
            if n == Screen::Main && fe.main.is_some() { fe.main_open_animation = Some(get_time()); }
            if n == Screen::Heroes && fe.heroes_ui.is_some() { fe.hero_open_animation = Some(get_time()); }
            fe.drag = None;
            fe.hero_drag = None;
            fe.rebinding = None;
            fe.screen = n;
        }
        if std::env::var_os("RRBTD6_AUTOTEST").is_some() && fe.screen==Screen::Settings && std::env::var_os("RRBTD6_SETTINGS_ACCOUNT").is_some() && self.account_ui.backdrop.is_none(){self.account_ui.open(&fe.root);}
        if self.account_ui.is_open() && self.account_ui.backdrop.is_none(){self.account_ui.backdrop=Some(crate::menus::Backdrop::capture_sharp());}
        out
    }
}

#[cfg(test)]
mod animation_tests {
    use super::{curve_value,hero_collection_total,apply_animation,Node};
    use serde_json::json;

    #[test]
    fn streamed_cubic_switches_at_original_key_time() {
        let keys = json!([[0.0, 2.0, -3.0, 0.0, 1.0], [1.0, 0.0, 0.0, 2.0, 5.0]]);
        assert_eq!(curve_value(&keys, 0.5), Some(0.5));
        assert_eq!(curve_value(&keys, 1.0), Some(5.0));
        assert_eq!(curve_value(&keys, 1.25), Some(5.5));
    }
    #[test]
    fn title_name_obeys_native_tmp_alpha_reveal_in_old_and_new_exports() {
        let mut node=Node::from_json(&json!({"name":"Scene","children":[{"name":"Name",
            "comps":[{"type":"TextMeshProUGUI","m_text":"Synthetic","color":[1.0,1.0,1.0,1.0]}]}]}));
        let mut runtime=json!({"animators":[{"controller":"Title","clips":[{"name":"Open",
            "start":0.0,"stop":4.8,"bindings":[{"path":"Name","type":114,"attribute":4185109675u64,
            "property":null,"curves":[[[-3.4e38,0.0,0.0,0.0,0.0],
                [4.5,0.0,0.0,4.0,0.0],[4.75,0.0,0.0,0.0,1.0]]]}]}]}]});
        for property in [json!(null),json!("m_fontColor.a")] {
            runtime["animators"][0]["clips"][0]["bindings"][0]["property"]=property;
            for (time,alpha) in [(2.0,0.0),(4.5,0.0),(4.625,0.5),(4.8,1.0)] {
                apply_animation(&mut node,&runtime,"Title","Open",Some(time));
                assert_eq!(node.find("Name").unwrap().txt.as_ref().unwrap().color.a,alpha);
            }
        }
    }
    #[test]
    fn hero_counter_counts_base_appearances_and_skins_with_source_eligibility() {
        let data=json!({"Quincy":{"skins":[{"default":true,"collection_counted":true},
            {"default":false,"collection_counted":true}]},
            "Sauda":{"skins":[{"default":true,"collection_counted":true},
            {"id":"RedSauda","default":false,"collection_counted":false}]}});
        assert_eq!(hero_collection_total(&data),3);
    }
    #[test]
    fn stripped_idle_channel_preserves_opacity_but_real_zero_is_applied() {
        let mut node=Node::from_json(&json!({"name":"Scene","children":[{"name":"Background",
            "comps":[{"type":"Image","color":[0.0,0.0,0.0,1.0]}]}]}));
        let mut runtime=json!({"animators":[{"controller":"Loading","clips":[{"name":"Idle",
            "start":0.0,"stop":1.0,"bindings":[{"path":"Background","property":"m_Color.a",
            "start":[],"end":[],"curves":[]}]}]}]});
        apply_animation(&mut node,&runtime,"Loading","Idle",Some(0.5));
        assert_eq!(node.find("Background").unwrap().img.as_ref().unwrap().color.a,1.0);
        runtime["animators"][0]["clips"][0]["bindings"][0]["curves"]=json!([[[0.0,0.0,0.0,0.0,0.0]]]);
        apply_animation(&mut node,&runtime,"Loading","Idle",Some(0.5));
        assert_eq!(node.find("Background").unwrap().img.as_ref().unwrap().color.a,0.0);
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    fn input(y: f32, pressed: bool, held: bool, released: bool, wheel: f32) -> ScrollInput {
        ScrollInput { pointer: vec2(50.0,y), pressed, held, released, wheel, dt: 1.0/60.0, scale: 1.0 }
    }
    #[test]
    fn drag_scrolls_without_clicking_and_keeps_ownership_outside_viewport() {
        let area = Rect::new(0.0,0.0,100.0,100.0);
        let mut s = ScrollState::default(); let mut drag = None;
        assert!(!s.update(&mut drag, 0, area, 1000.0, input(80.0,true,true,false,0.0)));
        assert!(!s.update(&mut drag, 0, area, 1000.0, input(-20.0,false,true,false,0.0)));
        assert_eq!(s.offset,100.0);
        assert!(!s.update(&mut drag, 0, area, 1000.0, input(-20.0,false,false,true,0.0)));
        assert!(drag.is_none());
    }
    #[test]
    fn scroll_limit_uses_full_content_not_its_clipped_screen_rect() {
        let mut root=Node::from_json(&serde_json::json!({"name":"Root","active":true,"children":[
            {"name":"View","active":true},{"name":"Content","active":true}]}));
        root.find_mut("View").unwrap().screen=Rect::new(0.0,0.0,200.0,100.0);
        let content=root.find_mut("Content").unwrap();
        content.screen=Rect::new(0.0,0.0,200.0,100.0);
        content.unclipped_screen=Rect::new(0.0,0.0,200.0,1000.0);
        assert_eq!(scroll_limit(&root,"View","Content",1.0),900.0);
    }
    #[test]
    fn hidden_parent_cannot_leave_clickable_children() {
        let mut root=Node::from_json(&serde_json::json!({"name":"Root","active":true,"children":[
            {"name":"HiddenPage","active":false,"children":[{"name":"Button","active":true}]}]}));
        root.find_mut("HiddenPage/Button").unwrap().screen=Rect::new(0.0,0.0,200.0,100.0);
        assert!(root.rect("HiddenPage/Button").is_none());
    }
    #[test]
    fn click_releases_without_scrolling_and_wheel_clamps() {
        let area=Rect::new(0.0,0.0,100.0,100.0);
        let mut s=ScrollState::default(); let mut drag=None;
        s.update(&mut drag,0,area,300.0,input(50.0,true,true,false,0.0));
        assert!(s.update(&mut drag,0,area,300.0,input(50.0,false,false,true,0.0)));
        s.update(&mut drag,0,area,300.0,input(50.0,false,false,false,-10.0));
        assert_eq!(s.offset,300.0);
        s.update(&mut drag,0,area,300.0,input(50.0,false,false,false,10.0));
        assert_eq!(s.offset,0.0);
    }
}



#[cfg(test)]
mod custom_match_tests {
    use super::*;
    fn planned() -> crate::community_index::Planned {
        crate::community_index::Planned { map: "m".into(), mode: "Medium".into(), challenge: Default::default(), mods: Vec::new() }
    }
    #[test]
    fn start_asks_to_overwrite_only_when_a_custom_save_exists() {
        assert!(matches!(start_custom(false, planned()), CustomStart::Play(_)));
        assert!(matches!(start_custom(true, planned()), CustomStart::Confirm(_)));
    }
}

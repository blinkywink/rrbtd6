//! Full-screen menus opened from the in-game HUD, built from the game's UI scenes
//! (tools/assets/dump_ui_prefab.py): PauseScreenUI (gear button) and TowerUpgradesUI's
//! UpgradeScreen (shop "Upgrades" button) with CommonForegroundUI's back button. Both sit on
//! CommonBackgroundUI's backdrop: a blurred, tinted snapshot of the game (BlurRawImg).

use crate::game::Game;
use crate::hud::{money, Hud};
use crate::ui::{find_icon, Sprites};
use crate::uitree::{draw_tree, Ctx, Node, Rt, R};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::Path;

/// CommonBackgroundScreen BlurRawImg colour.
const BLUR_TINT: Color = Color::new(0.4039, 0.4706, 0.4941, 1.0);
const VIGNETTE_MUL: f32 = 0.7;
const VIGNETTE_POW: f32 = 1.0;

thread_local! {
    /// The Upgrades screen's tiled background, created on first draw (GPU objects stay on
    /// the render thread; `Menus` itself is built on a loader thread).
    static UPGRADE_PATTERN: std::cell::RefCell<Option<Option<crate::frontend::HeroPattern>>> = const { std::cell::RefCell::new(None) };
}

const PAUSE: &str = "Canvas/PauseMenuPanel";
const VICTORY: &str = "Canvas/VictoryPanel";
const DEFEAT: &str = "Canvas/DefeatPanel";
const UPG: &str = "MainMenuCanvas/UpgradeScreen";
const FORE: &str = "Canvas/ForegroundScreen";
const PORTRAIT: &str = "MainMenuCanvas/UpgradeScreen/UpgradeInfo/UpgradeDetails/UpgradePortrait";
const PARAGON: &str = "MainMenuCanvas/UpgradeScreen/UpgradeInfo/ParagonContainer/ParagonPanel/Upgrade";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Pause,
    Upgrades,
    /// VictoryUI: the mode's last round beaten.
    Victory,
    /// DefeatUI: out of lives.
    Defeat,
    /// ParagonConfirmationPopup: buy the selected tower's Paragon, investing extra cash.
    Paragon,
    /// CoopVictoryUI: a co-op match won (coop_end.rs).
    CoopVictory,
    /// CoopDefeatUI: a co-op match lost (coop_defeat.rs).
    CoopDefeat,
    /// LevelUpUI and its rewards' screens (level_up.rs).
    LevelUp,
}

#[derive(Clone, Copy)]
pub enum MenuAction {
    Close,
    Hotkeys,
    Advanced,
    Restart,
    /// Victory screen: keep playing (freeplay).
    Freeplay,
    /// Back to the main menu.
    Home,
    /// Defeat: Continue, paid for (Game::continue_after_defeat).
    Continue,
    /// Buy the Paragon of tower `menus.paragon_tower` with this much extra cash.
    BuyParagon(f64),
    /// Victory / defeat: hide the screen to look at the map.
    ReviewMap,
    ToggleAuto,
    /// Pause-screen sliders changed: (music, sound effects, hero voice), each 0..=1.
    Volume([f32; 3]),
    /// The pause screen's Drag & Drop radio: true for Drag & Drop, false for Lock & Drop.
    DragAndDrop(bool),
    /// Jukebox: previous (-1) / next (+1) track.
    Track(i32),
    ToggleLoop,
    ToggleShuffle,
}

/// Pause-screen slider objects, in `MenuAction::Volume` order.
const SLIDERS: [&str; 3] = ["MusicBG", "FXBG", "HeroVOBG"];

/// The game frame behind a menu, blurred and tinted (or as it was, for the end screens,
/// whose own Lightbox dims it).
#[derive(Clone)]
pub struct Backdrop {
    tex: Texture2D,
    sharp: bool,
}

impl Backdrop {
    /// Snapshot of what has been drawn so far this frame.
    pub fn capture() -> Backdrop {
        Self::capture_with(std::env::var_os("RRBTD6_CPU_MENU_SNAPSHOT").is_some())
    }
    fn capture_with(use_reference:bool)->Backdrop {
        let img = if use_reference {get_screen_data()}else{downsample_menu_snapshot()};
        let (w, h) = (img.width as usize, img.height as usize);
        // Downsample 8x, then two separable box-blur passes.
        let k=if use_reference{8}else{1};
        let (sw, sh) = ((w / k).max(1), (h / k).max(1));
        let mut px = vec![[0f32; 3]; sw * sh];
        for y in 0..sh {
            for x in 0..sw {
                let mut acc = [0f32; 3];
                for dy in 0..k {
                    for dx in 0..k {
                        let i = ((y * k + dy).min(h - 1) * w + (x * k + dx).min(w - 1)) * 4;
                        for c in 0..3 {
                            acc[c] += img.bytes[i + c] as f32;
                        }
                    }
                }
                px[y * sw + x] = acc.map(|v| v / (k * k) as f32);
            }
        }
        for _ in 0..2 {
            px = box_blur(&px, sw, sh, 3, true);
            px = box_blur(&px, sw, sh, 3, false);
        }
        // NinjaKiwi/BTD6/VignetteUI (CommonBackground's vignetteMat, _Pow 1, _mul 0.7):
        // colour *= saturate(1 - _mul * pow(|uv * 2 - 1|, _Pow)).
        for y in 0..sh {
            for x in 0..sw {
                let uv = vec2((x as f32 + 0.5) / sw as f32, (y as f32 + 0.5) / sh as f32);
                let d = (uv * 2.0 - Vec2::ONE).length();
                let k = (1.0 - VIGNETTE_MUL * d.powf(VIGNETTE_POW)).clamp(0.0, 1.0);
                px[y * sw + x] = px[y * sw + x].map(|c| c * k);
            }
        }
        let bytes: Vec<u8> = px.iter().flat_map(|p| [p[0] as u8, p[1] as u8, p[2] as u8, 255]).collect();
        let tex = Texture2D::from_rgba8(sw as u16, sh as u16, &bytes);
        tex.set_filter(FilterMode::Linear);
        Backdrop { tex, sharp: false }
    }

    /// The frame unchanged.
    pub fn capture_sharp() -> Backdrop {
        let img = get_screen_data();
        let tex = Texture2D::from_image(&img);
        tex.set_filter(FilterMode::Linear);
        Backdrop { tex, sharp: true }
    }

    pub fn draw(&self) {
        self.draw_tinted(if self.sharp { WHITE } else { BLUR_TINT });
    }

    /// CommonBackgroundScreen's per-screen colour (e.g. hero SkinData's tint override).
    pub(crate) fn draw_tinted(&self, tint: Color) {
        // Screen data rows run bottom-up.
        draw_texture_ex(&self.tex, 0.0, 0.0, tint, DrawTextureParams {
            dest_size: Some(vec2(screen_width(), screen_height())),
            flip_y: true,
            ..Default::default()
        });
    }
}

impl Backdrop {
    /// The end screens' background: CommonBackgroundScreen.TakeSnapshotWithBlurCB's quarter-size
    /// snapshot of the map camera, blurred, in blurRawImg (its colour BLUR_TINT, no vignette).
    /// Taken before the HUD draws; the HUD goes over it sharp, then the screen's Lightbox. The
    /// real VictoryUI / DefeatUI frames fit a Gaussian of 2.25 quarter-size pixels (about 9 px
    /// at 1080p) within 1.3 / 255 (median).
    pub fn capture_map_blur() -> Backdrop {
        let img = get_screen_data();
        let (w, h) = (img.width as usize, img.height as usize);
        let (sw, sh) = ((w / 4).max(1), (h / 4).max(1));
        let mut px = vec![[0f32; 3]; sw * sh];
        for y in 0..sh {
            for x in 0..sw {
                let mut acc = [0f32; 3];
                for dy in 0..4 {
                    for dx in 0..4 {
                        let i = ((y * 4 + dy).min(h - 1) * w + (x * 4 + dx).min(w - 1)) * 4;
                        for c in 0..3 {
                            acc[c] += img.bytes[i + c] as f32;
                        }
                    }
                }
                px[y * sw + x] = acc.map(|v| v / 16.0);
            }
        }
        // Separable Gaussian, sigma 2.25 (quarter-size pixels), edges clamped.
        const SIGMA: f32 = 2.25;
        let r = (SIGMA * 3.0).ceil() as i32;
        let k: Vec<f32> = (-r..=r).map(|d| (-(d * d) as f32 / (2.0 * SIGMA * SIGMA)).exp()).collect();
        let norm: f32 = k.iter().sum();
        for horizontal in [true, false] {
            let src = px.clone();
            for y in 0..sh {
                for x in 0..sw {
                    let mut acc = [0f32; 3];
                    for (j, kv) in k.iter().enumerate() {
                        let d = j as i32 - r;
                        let (xx, yy) = if horizontal { ((x as i32 + d).clamp(0, sw as i32 - 1), y as i32) } else { (x as i32, (y as i32 + d).clamp(0, sh as i32 - 1)) };
                        let p = src[yy as usize * sw + xx as usize];
                        for c in 0..3 {
                            acc[c] += p[c] * kv;
                        }
                    }
                    px[y * sw + x] = acc.map(|v| v / norm);
                }
            }
        }
        let t = [BLUR_TINT.r, BLUR_TINT.g, BLUR_TINT.b];
        let bytes: Vec<u8> = px.iter().flat_map(|p| [(p[0] * t[0]) as u8, (p[1] * t[1]) as u8, (p[2] * t[2]) as u8, 255]).collect();
        let tex = Texture2D::from_rgba8(sw as u16, sh as u16, &bytes);
        tex.set_filter(FilterMode::Linear);
        // The tint is in the pixels: drawn as is.
        Backdrop { tex, sharp: true }
    }
}

/// Compile and exercise the blur-copy pipeline while the loading screen is active.
pub fn warm_menu_snapshot(){let _=downsample_menu_snapshot();}

/// Actual-context pixel guard, including orientation and blur-edge behavior.
pub fn verify_menu_snapshot(){
    let (w,h)=(screen_width() as u16,screen_height() as u16);
    let bytes:Vec<u8>=(0..h as usize).flat_map(|y|(0..w as usize).flat_map(move|x|
        [((x*17+y*3)%256) as u8,((y*7+x/9)%256) as u8,((x/13+y/11)%2*255) as u8,255])).collect();
    let texture=Texture2D::from_rgba8(w,h,&bytes);texture.set_filter(FilterMode::Nearest);
    set_default_camera();clear_background(BLACK);draw_texture(&texture,0.0,0.0,WHITE);
    let reference=Backdrop::capture_with(true).tex.get_texture_data();
    let actual=Backdrop::capture_with(false).tex.get_texture_data();
    assert_eq!((reference.width,reference.height),(actual.width,actual.height));
    let worst=reference.bytes.iter().zip(&actual.bytes).map(|(a,b)|a.abs_diff(*b)).max().unwrap_or(0);
    assert!(worst<=2,"GPU menu snapshot differs from CPU reference by {worst}/255");
    eprintln!("menu-snapshot: CPU/GPU pixel guard passed, {}x{}, max channel difference {worst}/255",w,h);
}

/// Average the same 8x8 blocks as the CPU reference, before reading pixels back.
/// Sixteen bilinear taps each average four source pixels. The remaining blur,
/// vignette, tint and orientation use the existing CPU path unchanged.
fn downsample_menu_snapshot()->Image {
    thread_local!{static MATERIAL:std::cell::RefCell<Option<Material>>=const{std::cell::RefCell::new(None)};}
    unsafe{get_internal_gl().flush();}
    // Snapshot dimensions are framebuffer pixels, including Windows DPI scale.
    let (fw,fh)=macroquad::miniquad::window::screen_size();
    let (w,h)=(fw as u32,fh as u32);
    let source=render_target(w.max(1),h.max(1));source.texture.set_filter(FilterMode::Linear);
    source.texture.grab_screen();
    let (sw,sh)=((w/8).max(1),(h/8).max(1));let target=render_target(sw,sh);
    MATERIAL.with(|cache|{
        let mut cache=cache.borrow_mut();
        let material=cache.get_or_insert_with(||load_material(ShaderSource::Glsl{
            vertex:r#"#version 100
attribute vec3 position;
uniform mat4 Model;
uniform mat4 Projection;
void main(){gl_Position=Projection*Model*vec4(position,1.0);}
"#,
            fragment:r#"#version 100
precision highp float;
uniform sampler2D Texture;
uniform vec2 SourceSize;
void main(){
    vec2 origin=floor(gl_FragCoord.xy)*8.0;
    vec3 total=vec3(0.0);
    for(int y=0;y<4;y++){
        for(int x=0;x<4;x++){
            vec2 pixel=origin+vec2(float(x)*2.0+1.0,float(y)*2.0+1.0);
            total+=texture2D(Texture,pixel/SourceSize).rgb;
        }
    }
    gl_FragColor=vec4(total/16.0,1.0);
}
"#},MaterialParams{uniforms:vec![UniformDesc::new("SourceSize",UniformType::Float2)],..Default::default()}).expect("menu downsample shader"));
        material.set_uniform("SourceSize",vec2(w.max(1) as f32,h.max(1) as f32));
        push_camera_state();
        let mut camera=Camera2D::from_display_rect(Rect::new(0.0,0.0,sw as f32,sh as f32));camera.render_target=Some(target.clone());
        set_camera(&camera);clear_background(BLACK);gl_use_material(material);
        draw_texture_ex(&source.texture,0.0,0.0,WHITE,DrawTextureParams{dest_size:Some(vec2(sw as f32,sh as f32)),..Default::default()});
        unsafe{get_internal_gl().flush();}gl_use_default_material();pop_camera_state();
    });
    target.texture.get_texture_data()
}

fn box_blur(src: &[[f32; 3]], w: usize, h: usize, r: usize, horizontal: bool) -> Vec<[f32; 3]> {
    let mut out = vec![[0f32; 3]; src.len()];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 3];
            let mut n = 0.0;
            for k in 0..=2 * r {
                let o = k as isize - r as isize;
                let (sx, sy) = if horizontal { (x as isize + o, y as isize) } else { (x as isize, y as isize + o) };
                if sx < 0 || sy < 0 || sx >= w as isize || sy >= h as isize {
                    continue;
                }
                let p = src[sy as usize * w + sx as usize];
                for c in 0..3 {
                    acc[c] += p[c];
                }
                n += 1.0;
            }
            out[y * w + x] = acc.map(|v| v / n);
        }
    }
    out
}

/// English.xml `<T id="..">text</T>` entries.
pub(crate) fn load_loc(path: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(s) = std::fs::read_to_string(path) else { return out };
    for part in s.split("<T id=\"").skip(1) {
        let Some((id, rest)) = part.split_once("\">") else { continue };
        let Some((text, _)) = rest.split_once("</T>") else { continue };
        let unescape = |t: &str| t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
        out.entry(unescape(id)).or_insert_with(|| unescape(text));
    }
    // LocsTextReplacer (Main.<LoadLocs>d__32, @0x1805007a0): "{INPUT_TYPE}" in any text is
    // GetText of the input word, "Click" in the PC build (its closure gets "Tap", then "Click";
    // INFERRED: the mobile builds keep "Tap"). (SHERIFF_NAME, the other replacer, names a hero the
    // clone doesn't have.)
    let word_key = if cfg!(any(target_os = "ios", target_os = "android")) { "Tap" } else { "Click" };
    let word = out.get(word_key).cloned().unwrap_or_else(|| word_key.to_string());
    for v in out.values_mut() {
        if v.contains("{INPUT_TYPE}") {
            *v = v.replace("{INPUT_TYPE}", &word);
        }
    }
    // Spike Factory 002's UpgradeModel.name ("Directed Spikes") was renamed in English.xml.
    for (alias, target) in [
        ("Directed Spikes", "Smart Spikes"),
        ("Directed Spikes Description", "Smart Spikes Description"),
    ] {
        if !out.contains_key(alias) {
            if let Some(v) = out.get(target).cloned() {
                out.insert(alias.to_string(), v);
            }
        }
    }
    out
}

/// CalloutUiData components (VictoryPanel/CalloutData/Data/*): calloutId -> (headerLoc,
/// subTextLoc, sprite); the first of an id (InitialisePlayerStatsPanel looks the id up).
/// CalloutUiData by calloutId: the first of each, or the last (`last`: GetComponentsInChildren
/// searched to the end, as the co-op screens do).
pub(crate) fn callout_ui(path: &Path, last: bool) -> HashMap<u32, (String, String, Option<String>)> {
    fn walk(n: &serde_json::Value, out: &mut HashMap<u32, (String, String, Option<String>)>, last: bool) {
        for c in n["comps"].as_array().into_iter().flatten().filter(|c| c["type"] == "CalloutUiData") {
            if let Some(id) = c["calloutId"].as_u64() {
                let entry = (c["headerLoc"].as_str().unwrap_or("").into(), c["subTextLoc"].as_str().unwrap_or("").into(), c["sprite_name"].as_str().map(String::from));
                if last { out.insert(id as u32, entry); } else { out.entry(id as u32).or_insert(entry); }
            }
        }
        for ch in n["children"].as_array().into_iter().flatten() {
            walk(ch, out, last);
        }
    }
    let mut out = HashMap::new();
    if let Some(v) = std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) {
        walk(&v, &mut out, last);
    }
    out
}

/// Seconds of an Animator clip (its stop - start).
pub(crate) fn end_clip_len(data: &serde_json::Value, controller: &str, clip: &str) -> f32 {
    data["animators"].as_array().into_iter().flatten()
        .filter(|a| a["controller"].as_str() == Some(controller))
        .flat_map(|a| a["clips"].as_array().into_iter().flatten())
        .find(|c| c["name"].as_str() == Some(clip))
        .map_or(0.0, |c| (c["stop"].as_f64().unwrap_or(0.0) - c["start"].as_f64().unwrap_or(0.0)) as f32)
}

/// Plays a looping clip of the controller exported at one object on another object of the same
/// prefab: the first animator with `controller` has its bindings moved from its own path to `at`.
fn play_looping_at(root: &mut Node, data: &serde_json::Value, controller: &str, clip: &str, at: &str, elapsed: f32) {
    let Some(animator) = data["animators"].as_array().into_iter().flatten().find(|a| a["controller"].as_str() == Some(controller)) else { return };
    let Some(from) = animator["path"].as_str() else { return };
    let len = end_clip_len(data, controller, clip);
    let mut moved = animator.clone();
    for c in moved["clips"].as_array_mut().into_iter().flatten() {
        for b in c["bindings"].as_array_mut().into_iter().flatten() {
            if let Some(p) = b["path"].as_str().and_then(|p| p.strip_prefix(from)).map(|rest| format!("{at}{rest}")) {
                b["path"] = p.into();
            }
        }
    }
    let t = if len > 0.0 { elapsed.rem_euclid(len) } else { 0.0 };
    crate::frontend::apply_animation(root, &serde_json::json!({ "animators": [moved] }), controller, clip, Some(t));
}

/// Write Defaults: whatever the controller's clips animate returns to its loaded value before the
/// playing state's clip writes its own.
pub(crate) fn reset_animated(n: &mut Node, pristine: &Node, data: &serde_json::Value, controller: &str) {
    for animator in data["animators"].as_array().into_iter().flatten().filter(|a| a["controller"].as_str() == Some(controller)) {
        for clip in animator["clips"].as_array().into_iter().flatten() {
            for b in clip["bindings"].as_array().into_iter().flatten() {
                let Some(path) = b["path"].as_str() else { continue };
                let (Some(dst), Some(src)) = (n.find_mut(path), pristine.find(path)) else { continue };
                dst.rt = src.rt;
                dst.active = src.active;
                dst.alpha = src.alpha;
                if let (Some(d), Some(s)) = (dst.img.as_mut(), src.img.as_ref()) {
                    d.color = s.color;
                }
                if let (Some(d), Some(s)) = (dst.txt.as_mut(), src.txt.as_ref()) {
                    d.color = s.color;
                }
            }
        }
    }
}

/// Scene dumps wrap the Canvas, whose RectTransform the Canvas component sizes to the screen.
pub(crate) fn scene(path: &Path) -> Option<Node> {
    let mut n = Node::load(path)?;
    for c in &mut n.children {
        c.rt = Rt::default();
    }
    // Gamepad button glyphs, assigned only when a controller is in use.
    n.hide_named(&["Jewel", "JewelIcon", "JewelBar"]);
    Some(n)
}

#[derive(Clone, Copy, PartialEq)]
enum Pick {
    /// (path, tier index 0-4).
    Upgrade(usize, usize),
    Paragon,
}

pub struct Menus {
    /// Trophies the game just won earned (DEVIATIONS.md), shown in the victory screen's
    /// rewards as a SmallBaseLootItem with the trophy icon.
    pub trophy_reward: u64,
    pub(crate) trophy_loot: Option<Node>,
    /// The co-op victory screen (coop_end.rs).
    pub(crate) coop_end: crate::coop_end::CoopEndScreen,
    /// The co-op defeat screen (coop_defeat.rs).
    pub(crate) coop_defeat: crate::coop_defeat::CoopDefeatScreen,
    pub(crate) level_up: crate::level_up::LevelUp,
    /// In a co-op match (a Continue is paid once the match applies it: Replica::continues).
    pub(crate) coop: bool,
    /// The Defeat screens' Continue / Restart popups (continue_popup.rs).
    pub(crate) continue_popup: crate::continue_popup::ContinuePopup,
    pause: Option<Node>,
    paragon: Option<Node>,
    /// The tower the Paragon popup is for, and its investment slider (0..=1).
    pub paragon_tower: usize,
    paragon_slide: f32,
    victory: Option<Node>,
    defeat: Option<Node>,
    /// VictoryUI / DefeatUI Animators (ui/runtime; controllers "Victory" / "Defeat", states with
    /// Write Defaults), each tree as loaded (those defaults), and the state playing: its clip,
    /// since when, and what its end leads to.
    end_runtime: [serde_json::Value; 2],
    end_pristine: [Option<Node>; 2],
    end_state: (&'static str, f64, Option<MenuAction>),
    /// VictoryUI's CalloutUiData by callout id: header and sub-text keys and the sprite.
    callout_ui: HashMap<u32, (String, String, Option<String>)>,
    /// DefeatScreen.bloonCauseDeathDisplayPrefab (a leaked bloon: its icon, "-damage").
    pub(crate) leak_entry: Option<Node>,
    /// PauseScreenUI's Animator clips (the jukebox's EQ, the Drag & Drop radio).
    pause_runtime: serde_json::Value,
    /// When the pause screen was last drawn: a gap means it opened again (its Animators restart).
    pause_drawn: f64,
    /// When it opened (the EQ's clock: unscaled time) and when the radio was last set.
    pause_opened: f64,
    radio_since: f64,
    /// Drag & Drop chosen over Lock & Drop (the game's PlayerPrefs "dropAndLock" 0, unset by
    /// default; settings.json "drop_and_lock").
    pub drag_and_drop: bool,
    upgrades: Option<Node>,
    fore: Option<Node>,
    /// UpgradePopup (description bubble) and its first-column variant.
    popup: Option<Node>,
    popup_col1: Option<Node>,
    pub loc: HashMap<String, String>,
    /// MenuBackgrounds.TowerUpgradesUI (image, colour, tiles, vignette) and the asset root.
    upgrade_bg: serde_json::Value,
    pub(crate) root: std::path::PathBuf,
    /// Upgrades screen: shop index of the shown tower and the picked upgrade.
    tower: usize,
    pick: Option<Pick>,
    upgrade_columns: usize,
    /// UpgradeDetails beginShowPopup / popupTimer: the card under the pointer, since when, and
    /// whether its description bubble is showing.
    hover: Option<(Pick, f64, bool)>,
    /// TowerUpgradesUI's Animators (ui/runtime/TowerUpgradesUI.json): the selection pulses.
    upgrade_runtime: serde_json::Value,
    /// The pick whose SelectedGlow is on and since when (its Animator restarts on activation).
    pick_since: (Option<Pick>, f64),
    /// The current pick was chosen before the account had loaded; redo it once it arrives.
    pick_without_account: bool,
    /// The Paragon TowerModel's portrait sprite per base tower (ui/runtime/paragon_portraits.json).
    paragon_portraits: HashMap<String, String>,
    /// TowerModels whose upgrade card shows the ability badge ("WizardMonkey-040"; "-000": the
    /// Paragon card), ui/runtime/upgrade_abilities.json.
    upgrade_abilities: std::collections::HashSet<String>,
    /// When the upgrade screen opened (UpgradeAnimation's default state, Open, starts then), and
    /// since when its Paragon panel has been on (ParagonPanel's default state, ParagonPanelOpen,
    /// restarts each time the panel is turned on).
    upgrades_opened: f64,
    paragon_panel_since: Option<f64>,
    /// When the upgrade screen started closing: MenuManager.CloseCurrentMenuInternal ->
    /// GameMenu.PlayReCloseAnimation sets AnimationIndex 1 (hasReCloseAnimation is off), Closed,
    /// and unloads the scene once CheckForAnimEnd sees the clip end.
    upgrades_closing: Option<f64>,
    /// Slider values (music, effects, hero voice) and the slider being dragged.
    pub volumes: [f32; 3],
    pub match_map: String,
    drag: Option<usize>,
    /// Jukebox state shown on the pause screen (set by the caller each frame).
    pub track_name: String,
    pub jukebox_controls: bool,
    pub loop_on: bool,
    pub shuffle_on: bool,
}

/// Unity `Slider` (left-to-right, whole-number off): the fill spans anchors x 0..v, the
/// handle sits at anchor x = v inside its slide area.
pub(crate) fn set_slider(p: &mut Node, sl: &str, v: f32) {
    if let Some(f) = p.find_mut(&format!("{sl}/Fill Area/Fill")) {
        f.rt.amin = Vec2::ZERO;
        f.rt.amax = vec2(v, 1.0);
        // (Was `vec2(0.0, size.y.min(0.0).max(0.0))`: always zero, NaN included.)
        f.rt.size = Vec2::ZERO;
    }
    if let Some(hd) = p.find_mut(&format!("{sl}/Handle Slide Area/Handle")) {
        hd.rt.amin = vec2(v, 0.0);
        hd.rt.amax = vec2(v, 1.0);
    }
}

impl Menus {
    /// An end screen opens: VictoryScreen on its stats (Callouts In), DefeatScreen at Defeat In;
    /// SummaryScreen.ReOpen (back from Review Map) at Summary In.
    /// The Defeat controller (its AnimatorController state machine): AnimationIndex 2 is Defeat In,
    /// 0 Callouts In (DefeatStatsIn), whose Next (3) runs Callouts Out (DefeatStatsOut) into Defeat
    /// In; Open sets 2 unless the game was in freeplay (SummaryScreenData.isFreeplay, as
    /// CoopDefeatScreen.Open @0x1808580e0), so a freeplay game over opens on the stats.
    pub fn open_end(&mut self, won: bool, reopen: bool, freeplay: bool) {
        let clip = match (won, reopen) {
            (true, false) => "VictoryStatsIn",
            (true, true) => "VictoryIn",
            (false, false) if freeplay => "DefeatStatsIn",
            (false, _) => "DefeatIn",
        };
        self.end_state = (clip, get_time(), None);
    }

    /// Autotest: the end screen's clip as if it had started `secs` earlier.
    pub fn end_rewind(&mut self, secs: f64) {
        self.end_state.1 -= secs;
    }

    pub fn private_coop(&mut self,enabled:bool){
        self.coop=enabled;
        if let Some(p)=&mut self.pause{p.set_active("Canvas/PauseMenuPanel/Bg/Buttons/Restart",!enabled);}
        if let Some(p)=&mut self.defeat{p.set_active("Canvas/DefeatPanel/Container/Buttons/RetryButton",!enabled);}
    }
    pub fn load(root: &Path) -> Menus {
        let dir = root.join("ui").join("prefabs");
        let loc = load_loc(&root.join("text").join("English.xml"));
        let mut pause = scene(&dir.join("PauseScreen.json"));
        if let Some(p) = pause.as_mut() {
            for n in [
                "BossRushTickets",
                "RogueStagePause",
                "ReportButton",
                "NkVerified",
                "ReportConfirmPopup",
                "Bg/ChallengeRules",
                "Bg/CTTileID",
                "Bg/Goals",
                "Bg/HorzLayout/PetSoundsObject",
                // DEVIATION: no game hints (PauseScreen's GameHints toggle).
                "Bg/GameHints",
                "Bg/Buttons/Store",
                "Bg/Buttons/ConsoleControls",
                "Bg/Buttons/RetryFromCheckpointBtn",
                "Bg/Buttons/PurchaseRaceTickets",
                // Perks are an account feature; the side tab holds nothing else.
                "Bg/SidePanelR",
                // DEVIATION: no Twitch integration.
                "Bg/SidePanel/ButtonGroup/TwitchButton",
            ] {
                p.set_active(&format!("{PAUSE}/{n}"), false);
            }
            // Without the Twitch button the ButtonGroup (a VerticalLayoutGroup from the top) moves
            // Hotkeys and Advanced up a slot; the side panel drops that slot (a 220 button and
            // 150 spacing) from its bottom.
            if let Some(n) = p.find_mut(&format!("{PAUSE}/Bg/SidePanel")) {
                n.rt.pos.y += 370.0 * (1.0 - n.rt.pivot.y);
                n.rt.size.y -= 370.0;
            }
            p.set_text(&format!("{PAUSE}/Bg/DifficultyText"), "");
            // PauseScreen.Awake: lockAndDropText = GetText("Lock & Drop") ("Drop & Lock" in English).
            if let Some(t) = loc.get("Lock & Drop") {
                p.set_text(&format!("{PAUSE}/Bg/DragAndDrop/LockAndDrop/TxtOn"), t);
            }
            // Jukebox toggles start off (the On variants are swapped in by the script).
            p.hide_named(&["LoopTrackOn", "ShuffleOn"]);
            // Volume sliders: values are applied each frame in `draw_pause`.
            for s in SLIDERS {
                set_slider(p, &format!("{PAUSE}/Bg/{s}/Slider"), 1.0);
            }
        }
        let mut upgrades = scene(&dir.join("UpgradeScreen.json"));
        let card = Node::load(&dir.join("UpgradeDetails.json"));
        let upgrade_runtime = std::fs::read_to_string(root.join("ui/runtime/TowerUpgradesUI.json")).ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).unwrap_or_default();
        if let Some(u) = upgrades.as_mut() {
            // Store and tower gift parts (the tower XP panel stays: UpdateUi shows it).
            for n in [
                "PurchaseButtons",
                // The Monkey XP "+" (a store product): hidden as SetIapButtons hides it when the
                // store has no product (DEVIATIONS 1).
                "TowerInfo/PurchaseTowerXPButton/PurchaseTowerXPButton",
                "TowerGiftUnlock",
                "GamepadInfoButton",
                "UpgradeInfo/UpgradeDetails/UpgradePortrait/Portrait/Tier5PortraitUnlockEffect",
            ] {
                u.set_active(&format!("{UPG}/{n}"), false);
            }
            if let Some(card) = card {
                for path in 1..=3 {
                    if let Some(row) = u.find_mut(&format!("{UPG}/UpgradeInfo/UpgradePaths/Path {path} Upgrades")) {
                        row.children = (0..5)
                            .map(|t| {
                                let mut c = card.clone();
                                c.name = format!("Upgrade{t}");
                                c
                            })
                            .collect();
                    }
                }
            }
            u.hide_named(&["NewUnlock", "RestrictedIcon", "AbilityImage"]);
            for p in [format!("{PORTRAIT}/Portrait/PortraitImage")] {
                if let Some(i) = u.find_mut(&p).and_then(|n| n.img.as_mut()) {
                    i.preserve = true;
                }
            }
        }
        let mut victory = scene(&dir.join("VictoryUI.json"));
        if let Some(v) = victory.as_mut() {
            // Account / event parts: rewards, accolades, golden bloon, Monkey Teams.
            // VictoryScreen.Open: completeObject (creation mode) and userChalObject (user play)
            // off, rewardsObject on; the golden bloon and Monkey Teams only when they were on.
            for n in ["Container/Background/Completed", "Container/Background/UserChalObject",
                "Container/Background/AccoladeFloats", "Container/GoldenBloonContainer", "Container/MonkeyTeamsContainer", "CalloutData"] {
                v.set_active(&format!("{VICTORY}/{n}"), false);
            }
        }
        let mut defeat = scene(&dir.join("DefeatUI.json"));
        if let Some(d) = defeat.as_mut() {
            // DefeatScreen.Open: no user challenge or alternate game-over message; regularObject
            // (the round) on. Body stays as the prefab has it (off); the continue button and the
            // lives-lost bloons are on.
            for n in ["Container/UserChalObject", "Container/AccoladeFloats", "Container/AlternateGameOverMessage"] {
                d.set_active(&format!("{DEFEAT}/{n}"), false);
            }
            d.set_active(&format!("{DEFEAT}/Container/RegularObject"), true);
        }
        let mut fore = scene(&dir.join("CommonForeground.json"));
        if let Some(f) = fore.as_mut() {
            for n in crate::frontend::FORE_HIDDEN {
                f.set_active(&format!("{FORE}/{n}"), false);
            }
        }
        Menus {
            trophy_reward: 0,
            trophy_loot: Node::load(&dir.join("SmallBaseLootItem.json")).map(|mut n| {
                n.name = "TrophyReward".into();
                n.set_sprite("Icon", Some("BloonjaminsIcon"));
                for p in ["AddOne", "Bonus", "LimitedTime"] { n.set_active(p, false); }
                n
            }),
            paragon: Node::load(&dir.join("ParagonConfirmationPopup.json")).map(|mut n| {
                n.hide_named(&["Jewel"]);
                n
            }),
            paragon_tower: 0,
            paragon_slide: 0.0,
            pause,
            end_runtime: ["VictoryUI", "DefeatUI"].map(|s| std::fs::read_to_string(root.join(format!("ui/runtime/{s}.json"))).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()),
            end_pristine: [victory.clone(), defeat.clone()],
            end_state: ("", 0.0, None),
            callout_ui: callout_ui(&dir.join("VictoryUI.json"), false),
            coop_end: crate::coop_end::CoopEndScreen::load(root, &dir),
            coop_defeat: crate::coop_defeat::CoopDefeatScreen::load(root, &dir),
            level_up: crate::level_up::LevelUp::load(root),
            coop: false,
            continue_popup: crate::continue_popup::ContinuePopup::load(&dir, &loc),
            leak_entry: Node::load(&dir.join("BloonCauseDeathDisplay.json")),
            pause_runtime: std::fs::read_to_string(root.join("ui/runtime/PauseScreenUI.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            pause_drawn: f64::NEG_INFINITY,
            pause_opened: 0.0,
            radio_since: 0.0,
            drag_and_drop: std::fs::read_to_string(root.join("settings.json")).ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .is_none_or(|v| v["drop_and_lock"].as_bool() != Some(true)),
            victory,
            defeat,
            upgrades,
            fore,
            popup: Node::load(&dir.join("UpgradePopup.json")),
            popup_col1: Node::load(&dir.join("UpgradePopupLeft.json")),
            loc,
            upgrade_bg: std::fs::read_to_string(root.join("ui/runtime/menu_backgrounds.json")).ok()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .map(|v| v["TowerUpgradesUI"].clone()).unwrap_or_default(),
            root: root.to_owned(),
            tower: 0,
            pick: None,
            upgrade_columns: 5,
            hover: None,
            upgrade_runtime,
            pick_since: (None, 0.0),
            pick_without_account: false,
            paragon_portraits: std::fs::read_to_string(root.join("ui/runtime/paragon_portraits.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            upgrade_abilities: std::fs::read_to_string(root.join("ui/runtime/upgrade_abilities.json")).ok()
                .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            upgrades_opened: 0.0,
            upgrades_closing: None,
            paragon_panel_since: None,
            volumes: [1.0; 3],
            match_map: String::new(),
            drag: None,
            track_name: String::new(),
            jukebox_controls: false,
            loop_on: false,
            shuffle_on: false,
        }
    }

    /// Display name of a music clip: the game's `GameUIMusicTrack<clip>` text if it has one,
    /// else the clip name without its "Music" prefix and variant letter, spaced ("Upbeat 1").
    pub fn track_display(&self, clip: Option<&str>) -> String {
        let Some(c) = clip else { return String::new() };
        if let Some(t) = self.loc.get(&format!("GameUIMusicTrack{c}")) {
            return t.clone();
        }
        let core = c.trim_start_matches("Music");
        let core = core.strip_suffix('A').filter(|x| x.ends_with(|ch: char| ch.is_ascii_alphanumeric())).unwrap_or(core);
        let mut out = String::new();
        let mut prev: Option<char> = None;
        for ch in core.chars() {
            if let Some(p) = prev {
                let boundary = (ch.is_ascii_uppercase() && (p.is_ascii_lowercase() || p.is_ascii_digit())) || (ch.is_ascii_digit() && !p.is_ascii_digit());
                if boundary {
                    out.push(' ');
                }
            }
            out.push(ch);
            prev = Some(ch);
        }
        out
    }

    pub fn available(&self, m: Menu) -> bool {
        match m {
            Menu::Pause => self.pause.is_some(),
            Menu::Upgrades => self.upgrades.is_some() && self.fore.is_some(),
            Menu::Victory => self.victory.is_some(),
            Menu::Paragon => self.paragon.is_some(),
            Menu::Defeat => self.defeat.is_some(),
            Menu::CoopVictory => self.coop_end.available(),
            Menu::CoopDefeat => self.coop_defeat.available(),
            Menu::LevelUp => self.level_up.is_open(),
        }
    }

    pub fn open_upgrades(&mut self, shop_index: usize) {
        self.tower = shop_index;
        self.pick = None;
        self.upgrades_opened = get_time();
        self.paragon_panel_since = None;
        self.upgrades_closing = None;
    }

    /// The upgrade screen was asked to close (Back, Escape): true once its Closed clip has
    /// played (the screen goes then); the first ask starts the clip.
    pub fn close_upgrades(&mut self) -> bool {
        let Some(since) = self.upgrades_closing else {
            self.upgrades_closing = Some(get_time());
            return false;
        };
        let done = get_time() - since >= end_clip_len(&self.upgrade_runtime, "UpgradeAnimation", "Closed") as f64;
        if done { self.upgrades_closing = None; }
        done
    }

    /// Autotest picks: RRBTD6_PICK=paragon the Paragon card, otherwise the path 1 tier 3 upgrade
    /// (screenshots of the description bubble).
    pub fn pick_first(&mut self) {
        self.pick = Some(if std::env::var("RRBTD6_PICK").as_deref() == Ok("paragon") { Pick::Paragon } else { Pick::Upgrade(0, 2) });
    }

    fn text(&self, key: &str) -> String {
        self.loc.get(key).cloned().unwrap_or_else(|| crate::spaced(key))
    }

    /// English.xml "<name> Description" (upgrade and tower descriptions).
    pub fn description(&self, name: &str) -> Option<&str> {
        self.loc.get(&format!("{name} Description")).map(String::as_str)
    }
}

/// On/off toggle look (the toggles' animators slide the knob and tint it).
fn set_toggle(n: &mut Node, knobs: &[&str], on: bool) {
    for k in knobs {
        if let Some(base)=k.strip_suffix("/BtnOn"){
            if let Some(bg)=n.find_mut(&format!("{base}/Bg")).and_then(|n|n.img.as_mut()){
                bg.color=if on{Color::from_rgba(129,255,0,255)}else{Color::from_rgba(56,32,15,255)};
            }
            if let Some(text)=n.find_mut(&format!("{base}/TxtOn")).and_then(|n|n.txt.as_mut()){
                text.color=if on{WHITE}else{Color::from_rgba(205,152,97,255)};
            }
        }
        if let Some(knob) = n.find_mut(k) {
            knob.rt.pos.x = if on { 80.0 } else { -80.0 };
            if let Some(i) = knob.img.as_mut() {i.color=WHITE;}
        }
    }
}

impl Hud {
    /// Draws an open menu over its backdrop; returns what was clicked.
    pub fn draw_menu(&mut self, menu: Menu, game: &Game, auto_start: bool) -> Vec<MenuAction> {
        let s = Hud::canvas_scale();
        let canvas = vec2(screen_width() / s, screen_height() / s);
        let full = R { min: Vec2::ZERO, size: canvas };
        match menu {
            Menu::Pause => self.draw_pause(game, full, canvas.y, s, auto_start),
            Menu::Upgrades => self.draw_upgrades(game, full, canvas.y, s),
            Menu::Victory | Menu::Defeat => self.draw_end(menu, game, full, canvas.y, s),
            Menu::Paragon => self.draw_paragon(game, full, canvas.y, s),
            Menu::CoopVictory => self.draw_coop_victory(game, full, canvas.y, s),
            Menu::CoopDefeat => self.draw_coop_defeat(game, full, canvas.y, s),
            Menu::LevelUp => {
                let mut ctx = Ctx { sprites: &mut self.sprites, fonts: &self.fonts, scale: s, canvas_h: canvas.y, clip: None };
                self.menus.level_up.draw(full, &mut ctx);
                if self.menus.level_up.is_open() { Vec::new() } else { vec![MenuAction::Close] }
            }
        }
    }

    /// ParagonConfirmationPopup: "Upgrade to Paragon", what gets absorbed, the "invest more
    /// cash" slider (0 .. the most that still adds power, capped by cash), the total, OK / Cancel.
    fn draw_paragon(&mut self, game: &Game, full: R, canvas_h: f32, s: f32) -> Vec<MenuAction> {
        let mut out = Vec::new();
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5));
        let t = self.menus.paragon_tower;
        let Some((cost, max, _)) = (t < game.towers.len()).then(|| game.paragon_quote(t)).flatten() else {
            out.push(MenuAction::Close);
            return out;
        };
        let max = max.min((game.cash - cost).max(0.0));
        let id = game.tower_defs[game.towers[t].def].0.clone();
        let name = self.menus.loc.get(&id).cloned().unwrap_or_else(|| crate::spaced(&id));
        let title = self.menus.loc.get("Paragon Title").cloned().unwrap_or_else(|| "Upgrade to Paragon".into());
        let body = self.menus.loc.get("Paragon Body").cloned().unwrap_or_default().replace("{0}", &name).replace("{1}", &format!("{name}s"));
        let ok = self.menus.text("OK");
        let cancel = self.menus.text("Cancel");
        let pdef = game.tower_tiers[game.towers[t].def].as_ref().and_then(|x| x.paragon.as_ref());
        let icon = pdef.and_then(|p| {
            let pname = self.menus.loc.get(&p.name).map(String::as_str).unwrap_or(&p.name);
            Some(p.icon.clone()).filter(|i| !i.is_empty())
                .or_else(|| find_icon(&self.icons, &p.name, &id, 0, 5))
                .or_else(|| find_icon(&self.icons, pname, &id, 0, 5))
                .or_else(|| find_icon(&self.icons, &format!("{id} Paragon"), &id, 3, 0))
        });
        let mut slide = self.menus.paragon_slide;
        let mut drag = self.menus.drag;
        let Some(p) = self.menus.paragon.as_mut() else { return out };
        const A: &str = "AnimatedObject";
        p.set_text(&format!("{A}/Banner/Title"), &title);
        if let Some(icon) = icon.as_deref() {
            p.set_sprite(&format!("{A}/Banner/BannerIcon/Icon"), Some(icon));
            if let Some(i) = p.find_mut(&format!("{A}/Banner/BannerIcon/Icon")).and_then(|n| n.img.as_mut()) {
                i.preserve = true;
            }
        }
        p.set_text(&format!("{A}/Description"), &body);
        p.set_text(&format!("{A}/Confirm/Text"), &ok);
        p.set_text(&format!("{A}/Cancel/Text"), &cancel);
        let sl = format!("{A}/Panel/InvestmentSlider/SliderCurrent");
        if !is_mouse_button_down(MouseButton::Left) {
            drag = None;
        }
        if p.clicked(&sl) {
            drag = Some(9);
        }
        if drag == Some(9) {
            if let Some(r) = p.rect(&format!("{sl}/Handle Slide Area")) {
                slide = ((mouse_position().0 - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
            }
        }
        if p.clicked(&format!("{A}/Panel/InvestmentSlider/LeftBtn")) {
            slide = (slide - 0.05).max(0.0);
        }
        if p.clicked(&format!("{A}/Panel/InvestmentSlider/RightBtn")) {
            slide = (slide + 0.05).min(1.0);
        }
        let extra = (max * slide as f64).round();
        let degree = game.paragon_degree_with(t, extra);
        set_slider(p, &sl, if max > 0.0 { slide } else { 0.0 });
        p.set_text(&format!("{sl}/Handle Slide Area/Handle/ValueCurrent"), &crate::hud::money(extra));
        p.set_text(&format!("{A}/Total/ValueTotal"), &crate::hud::money(cost + extra));
        p.set_text(&format!("{A}/DegreePrediction/ValueTotal"), &degree.to_string());
        if p.clicked(&format!("{A}/Confirm")) {
            out.push(MenuAction::BuyParagon(extra));
        }
        if p.clicked(&format!("{A}/Cancel")) || is_key_pressed(KeyCode::Escape) {
            out.push(MenuAction::Close);
        }
        let mut ctx = Ctx { sprites: &mut self.sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        draw_tree(p, full, &mut ctx);
        self.menus.paragon_slide = slide;
        self.menus.drag = drag;
        out
    }

    /// VictoryScreen / DefeatScreen through their Animator ("Victory" / "Defeat", int
    /// AnimationIndex): the victory opens on its player stats (Callouts In), Next (index 3) runs
    /// Callouts Out into Summary In; the defeat opens at index 2 (Defeat In); leaving runs the
    /// exit animation (index 1, Summary Out). Texts as VictoryScreen.Open / DefeatScreen.Open.
    fn draw_end(&mut self, menu: Menu, game: &Game, full: R, canvas_h: f32, s: f32) -> Vec<MenuAction> {
        let mut out = Vec::new();
        let won = menu == Menu::Victory;
        let k = if won { 0 } else { 1 };
        // (The screen under the Continue popup takes nothing meanwhile.)
        let popup_open = self.menus.continue_popup.is_open();
        if popup_open {
            crate::uitree::block_input(true);
        }
        let controller = if won { "Victory" } else { "Defeat" };
        if self.menus.end_state.0.is_empty() {
            self.menus.open_end(won, false, game.freeplay);
        }
        let now = get_time();
        let data = &self.menus.end_runtime[k];
        let len = |clip: &str| end_clip_len(data, controller, clip);
        // Callouts Out leaves for Summary In at exit time 1; an exit animation's end does what
        // was clicked.
        let (clip, began, then) = self.menus.end_state;
        if clip == "VictoryStatsOut" && now - began >= len(clip) as f64 {
            self.menus.end_state = ("VictoryIn", began + len(clip) as f64, None);
        } else if clip == "DefeatStatsOut" && now - began >= len(clip) as f64 {
            self.menus.end_state = ("DefeatIn", began + len(clip) as f64, None);
        } else if matches!(clip, "VictoryOut" | "DefeatOut") && now - began >= len(clip) as f64 {
            if let Some(a) = then {
                out.push(a);
                self.menus.end_state.2 = None;
            }
        }
        let (clip, began, _) = self.menus.end_state;
        let loc = &self.menus.loc;
        let text = |key: &str| loc.get(key).cloned().unwrap_or_else(|| key.to_string());
        let profile_name = crate::local_profile::get(&self.menus.root).name;
        let callouts = &self.menus.callout_ui;
        let paragon_portraits = &self.menus.paragon_portraits;
        let player_icon = self.menus.end_pristine[0].as_ref()
            .and_then(|p| p.find(&format!("{VICTORY}/Container/StatsBackground/PlayerStats/Player/TowerIcon")))
            .and_then(|t| t.img.as_ref()).and_then(|i| i.key().map(String::from));
        let mut continue_clicked = false;
        let sprites = &mut self.sprites;
        let Some(n) = (if won { self.menus.victory.as_mut() } else { self.menus.defeat.as_mut() }) else { return out };
        if let Some(pristine) = &self.menus.end_pristine[k] {
            reset_animated(n, pristine, data, controller);
        }
        crate::frontend::apply_animation(n, data, controller, clip, Some((now - began) as f32));
        if !won {
            let spin_len = end_clip_len(data, "DizzySpinAnimation", "spin").max(1e-3) as f64;
            crate::frontend::apply_animation(n, data, "DizzySpinAnimation", "spin", Some(((now - began).max(0.0) % spin_len) as f32));
        }
        // VictoryStatsIn turns MonkeyTeamsContainer on and the Victory clips GoldenBloonContainer;
        // neither Monkey Teams nor golden bloons are in this game (DEVIATIONS.md).
        n.set_active(&format!("{VICTORY}/Container/MonkeyTeamsContainer"), false);
        n.set_active(&format!("{VICTORY}/Container/GoldenBloonContainer"), false);
        if won {
            // The win's Monkey Money in VictoryScreen's rewards (LootPanel).
            let reward = self.menus.trophy_reward;
            if let (Some(template), Some(panel)) = (&self.menus.trophy_loot, n.find_mut(&format!("{VICTORY}/Container/Background/Rewards/LootPanel"))) {
                panel.children.retain(|c| c.name != "TrophyReward");
                if reward > 0 {
                    let mut item = template.clone();
                    item.set_text("Description", &format!("+{reward}"));
                    panel.children.push(item);
                }
            }
            n.set_active(&format!("{VICTORY}/Container/Background/Rewards"), reward > 0);
        }
        // SinglePlayerStatsPanel (VictoryUI's, and DefeatUI's for a freeplay game over: the same
        // panel under StatsContainer).
        if won || game.freeplay {
            let player = if won { format!("{VICTORY}/Container/StatsBackground/PlayerStats/Player") } else { format!("{DEFEAT}/StatsContainer/StatsBackground/PlayerStats/Player") };
            n.set_text(&format!("{player}/PlayerName"), &profile_name);
            // SinglePlayerStatsPanel: the session's stats (LocalizationManager.FormatLong), the
            // Monkey Star (the player's tower with the most pops: portrait, tiers, pops) and no
            // featured-tower callout.
            let count = |v: u64| money(v as f64).trim_start_matches('$').to_string();
            // Powers and Insta Monkeys don't exist in the clone: always 0.
            let st = game.stats;
            for (row, v) in [("GameObject/TowersPlacedValue", st.towers_placed as u64), ("GameObject (7)/PopsValue", st.pops),
                ("GameObject (1)/DamageValue", st.damage), ("GameObject (2)/EcoValue", st.eco.floor() as u64), ("GameObject (3)/MoabsValue", st.moabs()),
                ("GameObject (4)/PowersValue", 0), ("GameObject (5)/InstasValue", 0), ("GameObject (6)/AbilitiesValue", st.abilities as u64),
                ("GameObject (8)/Value", st.cash_spent.floor() as u64)] {
                n.set_text(&format!("{player}/StatsDetail/Layout/{row}"), &count(v));
            }
            // The featured callout (CalloutManager): its ribbon, header, "{0} ..." sub-text and its
            // portrait in place of the player's; none: the ribbon and texts off.
            let callout = crate::callouts::pick(&game.stats, &game.difficulty, game.freeplay_seed)
                .and_then(|(id, v)| callouts.get(&id).map(|ui| (ui.clone(), v)));
            for p in ["FeaturedTowerDetail/Ribbon", "FeaturedTowerDetail/MainInfoText", "FeaturedTowerDetail/SubInfoText"] {
                n.set_active(&format!("{player}/{p}"), callout.is_some());
            }
            if let Some(((header, sub, _), v)) = &callout {
                n.set_text(&format!("{player}/FeaturedTowerDetail/MainInfoText"), &text(header));
                n.set_text(&format!("{player}/FeaturedTowerDetail/SubInfoText"), &text(sub).replace("{0}", &(*v as u32).to_string()));
            }
            let icon = callout.as_ref().and_then(|((_, _, sp), _)| sp.clone()).filter(|s| sprites.has(s)).or(player_icon);
            n.set_sprite(&format!("{player}/TowerIcon"), icon.as_deref());
            let star = game.towers.iter().filter(|t| t.sub.is_none()).max_by_key(|t| t.pops);
            n.set_active(&format!("{player}/MonkeyStarDetail"), star.is_some());
            if let Some(t) = star {
                n.set_active(&format!("{player}/MonkeyStarDetail/PopInfo"), true);
                n.set_active(&format!("{player}/MonkeyStarDetail/CashInfo"), false);
                n.set_text(&format!("{player}/MonkeyStarDetail/PopInfo/PopCount"), &count(t.pops));
                let (info_text, icon) = monkey_star_info(sprites, game, t, Some(paragon_portraits), &text);
                n.set_text(&format!("{player}/MonkeyStarDetail/InstaTower/TowerInfo"), &info_text);
                n.set_sprite(&format!("{player}/MonkeyStarDetail/InstaTower/Icon"), icon.as_deref());
                n.set_active(&format!("{player}/MonkeyStarDetail/InstaTower/Icon"), icon.is_some());
            }
        }
        let summary = matches!(clip, "VictoryIn" | "DefeatIn");
        let mut state = self.menus.end_state;
        if won {
            // "Victory Body" with the difficulty's text (ReadonlyInGameData.selectedDifficulty).
            n.set_text(&format!("{VICTORY}/Container/Background/Body"), &text("Victory Body").replace("{0}", &text(&game.difficulty)));
            if clip == "VictoryStatsIn" && n.clicked(&format!("{VICTORY}/Container/NextButton/NextButton")) {
                state = ("VictoryStatsOut", now, None);
            }
            if summary {
                if n.clicked(&format!("{VICTORY}/Container/Buttons/HomeBtn")) {
                    out.push(MenuAction::Home);
                }
                if n.clicked(&format!("{VICTORY}/Container/Buttons/ReviewMapBtn")) {
                    state = ("VictoryOut", now, Some(MenuAction::ReviewMap));
                }
                // (No freeplay after a mod's `end_match`.)
                n.set_active(&format!("{VICTORY}/Container/Buttons/FreePlayBtn"), game.match_result.is_none());
                if game.match_result.is_none() && n.clicked(&format!("{VICTORY}/Container/Buttons/FreePlayBtn")) {
                    state = ("VictoryOut", now, Some(MenuAction::Freeplay));
                }
            }
        } else {
            // finalRoundTxt: the round lost on; continuePrice by that round (InGame.Lose:
            // Game::continue_cost).
            // (SummaryScreenData.finalRound is the round index: shown + 1, as CoopDefeatScreen.Open
            // formats "Game Over Round".)
            n.set_text(&format!("{DEFEAT}/Container/RegularObject/DiedRoundTxt"), &text("Game Over Round").replace("{0}", &(game.round + 1).to_string()));
            // continuePrice: 0 while the profile's continuesUsed is 0, shown as "Free".
            let cost = if crate::local_profile::free_continue(&self.menus.root) { text("Free") } else { game.continue_cost().to_string() };
            n.set_text(&format!("{DEFEAT}/Container/Buttons/ContinueButton/ContinueCost/CostValue"), &cost);
            // Not in freeplay (SummaryScreenData.isFreeplay false): AnimationIndex 2, title
            // GetText("Defeat"); in freeplay GetText("GameOverScreen").
            n.set_text(&format!("{DEFEAT}/TitleImage/TitleText"), &text(if game.freeplay { "GameOverScreen" } else { "Defeat" }));
            if clip == "DefeatStatsIn" && n.clicked(&format!("{DEFEAT}/StatsContainer/NextButton/NextButton")) {
                state = ("DefeatStatsOut", now, None);
            }
            // Bloons Leaked: a bloonCauseDeathDisplayPrefab per cause-of-defeat entry in the
            // bloonCoDContainer, its icon GameModel.GetBloon(id less "Reanimated").icon, its text
            // "-" + damage, shown when 0 < damage <= 50000.
            if let (Some(proto), Some(group)) = (self.menus.leak_entry.as_ref(), n.find_mut(&format!("{DEFEAT}/Container/LivesLostBloons/BloonGroup"))) {
                group.children = game.cause_of_defeat().into_iter().map(|(id, dmg)| {
                    let mut e = proto.clone();
                    let icon = game.bloon_sprite(&id.replace("Reanimated", "")).map(str::to_string);
                    if let Some(img) = e.img.as_mut() {
                        img.sprite = icon;
                    }
                    let shown = dmg > 0.0 && dmg <= 50000.0;
                    e.set_active("LivesCount", shown);
                    // Single.ToString: whole numbers without decimals.
                    let v = if dmg.fract() == 0.0 { format!("{}", dmg as i64) } else { format!("{dmg}") };
                    e.set_text("LivesCount", &format!("-{v}"));
                    e
                }).collect();
            }
            if summary {
                if n.clicked(&format!("{DEFEAT}/Container/Buttons/HomeButton")) {
                    out.push(MenuAction::Home);
                }
                if n.clicked(&format!("{DEFEAT}/Container/Buttons/RetryButton")) {
                    out.push(MenuAction::Restart);
                }
                if n.clicked(&format!("{DEFEAT}/Container/Buttons/ReviewMapBtn")) {
                    state = ("DefeatOut", now, Some(MenuAction::ReviewMap));
                }
                if game.continue_enabled() && n.clicked(&format!("{DEFEAT}/Container/Buttons/ContinueButton")) {
                    continue_clicked = true;
                }
            }
            // GameModel.continueEnabled (DisableContinueModModel: CHIMPS, Deflation): ContinueClick
            // does nothing without it; the button is left out.
            n.set_active(&format!("{DEFEAT}/Container/Buttons/ContinueButton"), game.continue_enabled());
        }
        self.menus.end_state = state;
        // The screen's CommonPanel picks the foreground's parts (DefeatUI: the Monkey Money
        // counter; VictoryUI: none), with the account's values. Its buy button is removed
        // (DEVIATIONS.md 1).
        let panel = n.common_panel().map(|p| p.money) == Some(true);
        let mut ctx = Ctx { sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        draw_tree(n, full, &mut ctx);
        self.end_overlays(panel, game, full, canvas_h, s, if continue_clicked { Some(false) } else { None }, popup_open, &mut out);
        out
    }

    /// After a Defeat screen's tree: the foreground's Monkey Money counter (when the screen's
    /// CommonPanel asks for it, with the account's values; its buy button is removed, DEVIATIONS.md
    /// 1) and the Continue / Restart popups. `ask`: Some(false) Continue was pressed, Some(true)
    /// Restart; `popup_open`: one was open as the frame began (the screen took no input).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn end_overlays(&mut self, money_panel: bool, game: &Game, full: R, canvas_h: f32, s: f32, ask: Option<bool>, popup_open: bool, out: &mut Vec<MenuAction>) {
        let mut ctx = Ctx { sprites: &mut self.sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        if let (true, Some(f)) = (money_panel, self.menus.fore.as_mut()) {
            for (path, on) in [("CashInfo", true), ("CashInfo/MoreBtn", false), ("CashInfo/DEBUGBtn", false), ("Back", false)] {
                f.set_active(&format!("{FORE}/{path}"), on);
            }
            crate::frontend::account_preview::bind(&self.menus.root, f);
            draw_tree(f, full, &mut ctx);
            for path in ["CashInfo", "Back"] {
                f.set_active(&format!("{FORE}/{path}"), path == "Back");
            }
        }
        let root = self.menus.root.clone();
        match ask {
            Some(false) => {
                let money = crate::local_profile::get(&root).monkey_money;
                self.menus.continue_popup.open(game.continue_cost(), crate::local_profile::free_continue(&root), money);
            }
            Some(true) => self.menus.continue_popup.restart(),
            None => {}
        }
        if popup_open {
            match self.menus.continue_popup.draw(full, &mut ctx) {
                // (The presser pays: ContinueAction_Impl, the local player's side.)
                Some(crate::continue_popup::Answer::Continue) => {
                    // (Co-op: ContinueAction_Impl charges the presser when the match applies it, so
                    // a press that comes second, refused, costs nothing: only checked here.)
                    let affordable = || crate::local_profile::free_continue(&root) || crate::local_profile::get(&root).monkey_money >= game.continue_cost() as u64;
                    if if self.menus.coop { affordable() } else { crate::local_profile::pay_continue(&root, game.continue_cost() as u64) } {
                        out.push(MenuAction::Continue);
                    } else {
                        let money = crate::local_profile::get(&root).monkey_money;
                        self.menus.continue_popup.open(game.continue_cost(), false, money);
                    }
                }
                Some(crate::continue_popup::Answer::Restart) => out.push(MenuAction::Restart),
                _ => {}
            }
            if !self.menus.continue_popup.is_open() {
                crate::uitree::block_input(false);
            }
        }
    }

    fn draw_pause(&mut self, game: &Game, full: R, canvas_h: f32, s: f32, auto_start: bool) -> Vec<MenuAction> {
        let mut out = Vec::new();
        let (mut vols, mut drag) = (self.menus.volumes, self.menus.drag);
        let (track_name, jukebox_controls, loop_on, shuffle_on) = (self.menus.track_name.clone(), self.menus.jukebox_controls, self.menus.loop_on, self.menus.shuffle_on);
        let match_label = {
            let map = if self.menus.match_map.is_empty() {
                String::new()
            } else {
                self.menus.loc.get(&self.menus.match_map).cloned().unwrap_or_else(|| crate::spaced(&self.menus.match_map))
            };
            let variant = game.mode_name.rsplit(' ').next().unwrap_or(&game.mode_name);
            let mode = if variant == game.difficulty {
                self.menus.text(&game.difficulty)
            } else {
                let key = if variant == "CHIMPS" { "Mode Clicks".to_owned() } else { format!("Mode {variant}") };
                self.menus.loc.get(&key).cloned().unwrap_or_else(|| self.menus.text(variant))
            };
            if map.is_empty() { mode } else { format!("{map} - {mode}") }
        };
        let now = get_time();
        if now - self.menus.pause_drawn > 0.25 {
            self.menus.pause_opened = now;
            self.menus.radio_since = now;
        }
        self.menus.pause_drawn = now;
        let (opened, radio_since, drag_and_drop) = (self.menus.pause_opened, self.menus.radio_since, self.menus.drag_and_drop);
        let runtime = &self.menus.pause_runtime;
        let Some(p) = self.menus.pause.as_mut() else { return out };
        // PauseScreenUI's opening animation (PauseAnimation.Open).
        crate::frontend::apply_animation(p, runtime, "PauseAnimation", "Open", Some((now - opened) as f32));
        p.set_text(&format!("{PAUSE}/Bg/DifficultyText"), &match_label);
        // Volume sliders: press on a slider (or its handle) and drag; value follows the cursor
        // across the handle slide area, like UnityEngine.UI.Slider.
        let (mx, my) = mouse_position();
        if !is_mouse_button_down(MouseButton::Left) {
            drag = None;
        }
        let before = vols;
        for (k, sname) in SLIDERS.iter().enumerate() {
            let sl = format!("{PAUSE}/Bg/{sname}/Slider");
            let area = p.rect(&format!("{sl}/Handle Slide Area")).or_else(|| p.rect(&sl));
            let hit = p.rect(&sl).is_some_and(|r| r.contains(vec2(mx, my)));
            if is_mouse_button_pressed(MouseButton::Left) && hit {
                drag = Some(k);
            }
            if drag == Some(k) {
                if let Some(r) = area {
                    vols[k] = ((mx - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
                }
            }
            set_slider(p, &sl, vols[k]);
        }
        if vols != before {
            out.push(MenuAction::Volume(vols));
        }
        for (k, sname) in SLIDERS.iter().enumerate() {
            p.set_text(&format!("{PAUSE}/Bg/{sname}/PercentText"), &format!("{}%", (vols[k] * 100.0).round()));
        }
        // Jukebox (MiniJukeBoxPlayer): track name, progress bar, previous / next, loop and shuffle toggles.
        let jb = format!("{PAUSE}/Bg/Jukebox");
        p.set_text(&format!("{jb}/TrackName"), &track_name);
        if let Some(img) = p.find_mut(&format!("{jb}/FillBarContainer/FillBar")).and_then(|n| n.img.as_mut()) {
            img.fill_amount = crate::frontend::jukebox::now_playing_progress().unwrap_or(0.0);
        }
        p.set_active(&format!("{jb}/Controls"), jukebox_controls);
        if jukebox_controls {
            p.set_active(&format!("{jb}/Controls/LoopTrackButton/LoopTrackOn"), loop_on);
            p.set_active(&format!("{jb}/Controls/LoopTrackButton/LoopTrackOff"), !loop_on);
            p.set_active(&format!("{jb}/Controls/ShufflePlaylistBtn/ShuffleOn"), shuffle_on);
            p.set_active(&format!("{jb}/Controls/ShufflePlaylistBtn/ShuffleOff"), !shuffle_on);
            if p.clicked(&format!("{jb}/Controls/PreviousTrack")) {
                out.push(MenuAction::Track(-1));
            }
            if p.clicked(&format!("{jb}/Controls/NextTrack")) {
                out.push(MenuAction::Track(1));
            }
            if p.clicked(&format!("{jb}/Controls/LoopTrackButton")) {
                out.push(MenuAction::ToggleLoop);
            }
            if p.clicked(&format!("{jb}/Controls/ShufflePlaylistBtn")) {
                out.push(MenuAction::ToggleShuffle);
            }
        }
        // TrackEQ: EQAnimation's default state, EQPlaying (looping; MiniJukeBoxPlayer never
        // changes it), on unscaled time from the screen's opening.
        let eq = end_clip_len(runtime, "EQAnimation", "EQPlaying").max(1e-3) as f64;
        crate::frontend::apply_animation(p, runtime, "EQAnimation", "EQPlaying", Some(((now - opened) % eq) as f32));
        // Drag & Drop / Lock & Drop: PauseScreen.ToggleDragAndDrop sets the ToggleRadio
        // Animator's VisibleState (On: Drag & Drop), its hit box toggling it.
        let radio = if drag_and_drop { "ToggleRadioOn" } else { "ToggleRadioOff" };
        crate::frontend::apply_animation(p, runtime, "ToggleRadio", radio, Some((now - radio_since) as f32));
        if p.clicked(&format!("{PAUSE}/Bg/DragAndDrop/DragAndDropHitBox")) {
            out.push(MenuAction::DragAndDrop(!drag_and_drop));
        }
        let cp = format!("{PAUSE}/Bg/ContinuousPlay");
        set_toggle(p, &[&format!("{cp}/BtnOn"), &format!("{cp}/ContinuousPlayHitBox/Position/BtnOnWithTint")], auto_start);
        if p.clicked(&format!("{cp}/ContinuousPlayHitBox")) {
            out.push(MenuAction::ToggleAuto);
        }
        if p.clicked(&format!("{PAUSE}/Bg/SidePanel/ButtonGroup/Hotkeys")) {out.push(MenuAction::Hotkeys);}
        if p.clicked(&format!("{PAUSE}/Bg/SidePanel/ButtonGroup/Accessibility")) {out.push(MenuAction::Advanced);}
        if p.clicked(&format!("{PAUSE}/Bg/Buttons/ContinueBtn")) {
            out.push(MenuAction::Close);
        }
        if p.clicked(&format!("{PAUSE}/Bg/Buttons/Home")) {
            out.push(MenuAction::Home);
        }
        if p.clicked(&format!("{PAUSE}/Bg/Buttons/Restart")) {
            out.push(MenuAction::Restart);
        }
        // Clicking outside the panel resumes (PauseScreen.backgroundBtn).
        let on_panel = p.rect(&format!("{PAUSE}/Bg")).is_some_and(|r| r.contains(vec2(mx, my)));
        if !on_panel && drag.is_none() && p.clicked(&format!("{PAUSE}/ClickBG")) {
            out.push(MenuAction::Close);
        }
        let mut ctx = Ctx { sprites: &mut self.sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        draw_tree(p, full, &mut ctx);
        self.menus.volumes = vols;
        self.menus.drag = drag;
        if let Some(&MenuAction::DragAndDrop(v)) = out.iter().find(|a| matches!(a, MenuAction::DragAndDrop(_))) {
            self.menus.drag_and_drop = v;
            self.menus.radio_since = now;
        }
        out
    }

    fn draw_upgrades(&mut self, game: &Game, full: R, canvas_h: f32, s: f32) -> Vec<MenuAction> {
        // While its Closed clip plays the screen takes no input; it goes when the clip has ended.
        let Some(since) = self.menus.upgrades_closing else { return self.draw_upgrades_screen(game, full, canvas_h, s) };
        let blocked = crate::uitree::input_blocked();
        crate::uitree::block_input(true);
        self.draw_upgrades_screen(game, full, canvas_h, s);
        crate::uitree::block_input(blocked);
        let len = end_clip_len(&self.menus.upgrade_runtime, "UpgradeAnimation", "Closed") as f64;
        if get_time() - since >= len { vec![MenuAction::Close] } else { Vec::new() }
    }

    fn draw_upgrades_screen(&mut self, game: &Game, full: R, canvas_h: f32, s: f32) -> Vec<MenuAction> {
        let mut out = Vec::new();
        // CommonBackgroundScreen draws MenuBackgrounds.TowerUpgradesUI (PowersPatternGreyBg,
        // 15 tiles per height, vignette .7) over the snapshot, in game and from the main menu.
        // UpgradeScreen.UpdateUi tints it with backgroundColour, or backgroundParagonColour
        // (0.52, 0, 1) when the shown tower's Paragon is owned (Btd6Player.HasUpgrade): every
        // upgrade is owned here, so every tower that has a Paragon shows the purple.
        let bg = &self.menus.upgrade_bg;
        let has_paragon = game.shop.get(self.menus.tower).and_then(|it| game.tower_defs.iter().position(|(n, _)| *n == it.id))
            .is_some_and(|d| game.tower_tiers[d].as_ref().is_some_and(|tt| tt.paragon.is_some()));
        if let Some(name) = bg["image"].as_str() {
            UPGRADE_PATTERN.with(|p| {
                let mut p = p.borrow_mut();
                let pattern = p.get_or_insert_with(|| crate::frontend::HeroPattern::from_file(&self.menus.root, name));
                if let Some(pattern) = pattern {
                    let colour = if has_paragon { Color::new(0.52, 0.0, 1.0, 1.0) } else { crate::ui::color(&bg["color"]).unwrap_or(WHITE) };
                    pattern.draw_config(colour,
                        bg["tiles"].as_f64().unwrap_or(-1.0) as f32, bg["vignette"].as_f64().unwrap_or(-1.0) as f32);
                }
            });
        }
        let towers: Vec<usize> = game.shop.iter().enumerate().filter(|(_, it)| !it.hero).map(|(i, _)| i).collect();
        let Some(item) = game.shop.get(self.menus.tower) else { return out };
        let id = item.id.clone();
        let def = game.tower_defs.iter().position(|(n, _)| *n == id);
        let tt = def.and_then(|d| game.tower_tiers[d].as_ref());
        let columns = tt.and_then(|t| t.upgrades.iter().map(|u| u.tier + 1).max())
            .unwrap_or(5).clamp(5, 9);
        let name_of = |path: usize, tier: usize| tt.and_then(|t| t.upgrades.iter().find(|u| u.path == path && u.tier == tier));
        let paragon = self.menus.loc.get(&format!("{id} Paragon")).cloned();
        let tower_name = self.menus.text(&id);
        let description = self.menus.text(&format!("{id} Description"));
        let icon_of = |icons: &HashMap<String, String>, name: &str, path: usize, tier: usize| find_icon(icons, name, &id, path, tier);
        let set = item.set;
        let tower_cost = item.cost;
        // UpdateUi: xpToSpend = GetText("XP") + ": " + FormatFloat(GetTowerXP(baseId), "N0").
        let xp = format!("{}: {}", self.menus.text("XP"), crate::tower_xp::format_n0(crate::tower_xp::get(&self.menus.root, &id)));
        let menus = &mut self.menus;
        let Some(u) = menus.upgrades.as_mut() else { return out };

        if columns != menus.upgrade_columns {
            resize_upgrade_rows(u, menus.upgrade_columns, columns);
            menus.upgrade_columns = columns;
        }

        u.set_text(&format!("{UPG}/TowerInfo/TowerTitle"), &tower_name);
        u.set_text(&format!("{UPG}/TowerInfo/XPToSpend"), &xp);
        u.set_text(&format!("{UPG}/TowerInfo/TowerDescription"), &description);
        let paragon_panel=paragon.is_some() && tt.is_some();
        if menus.pick.is_none() {
            menus.pick = if paragon_panel {
                Some(Pick::Paragon)
            } else {
                Some(Pick::Upgrade(0, 0))
            };
        }
        // Upgrade cards: all owned, so ResetUpgradeUnlocks calls SetPurchased(HasUpgrade(Paragon)):
        // the theme's owned sprite, or its paragonPurchased one once the Paragon is owned
        // (standardTheme UpgradeContainerBlue / UpgradeContainerSkillParagon; tier5Theme
        // UpgradeContainerTier5 for both). The picked one glows.
        for path in 0..3 {
            for tier in 0..columns {
                let c = format!("{UPG}/UpgradeInfo/UpgradePaths/Path {} Upgrades/Upgrade{tier}", path + 1);
                let up = name_of(path, tier);
                u.set_active(&c, tier < 5 || up.is_some());

                let container = if up.is_none() {
                    "UpgradeContainerGrey"
                } else if tier == 4 {
                    "UpgradeContainerTier5"
                } else if has_paragon {
                    "UpgradeContainerSkillParagon"
                } else {
                    "UpgradeContainerBlue"
                };
                u.set_sprite(&format!("{c}/UpgradeButton"), Some(container));
                let icon = up.and_then(|x| x.icon.clone().or_else(|| icon_of(&self.icons, &x.name, path, tier)))
                    .or_else(|| {
                        if tier < 5 || up.is_none() { return None; }
                        name_of(path, 4).and_then(|base| base.icon.clone().or_else(|| icon_of(&self.icons, &base.name, path, 4)))
                    });
                u.set_sprite(&format!("{c}/UpgradeButton/UpgradeIcon"), icon.as_deref());
                u.set_active(&format!("{c}/UpgradeButton/UpgradeIcon"), icon.is_some());
                if let Some(i) = u.find_mut(&format!("{c}/UpgradeButton/UpgradeIcon")).and_then(|n| n.img.as_mut()) {
                    i.preserve = true;
                }
                let label = up.map(|x| menus.loc.get(&x.name).cloned().unwrap_or_else(|| x.name.clone())).unwrap_or_default();
                u.set_text(&format!("{c}/UpgradeButton/UpgradeName"), &label);
                u.set_active(&format!("{c}/SelectedGlow"), menus.pick == Some(Pick::Upgrade(path, tier)));
                // UpgradeDetails.SetUpgrade: the ability badge when the TowerModel the card upgrades
                // to has an AbilityModel that isn't passive (export_upgrade_xp.py).
                let mut key = [b'0'; 3];
                key[path] = b'1' + tier as u8;
                let badge = up.is_some() && menus.upgrade_abilities.contains(&format!("{id}-{}", String::from_utf8_lossy(&key)));
                u.set_active(&format!("{c}/UpgradeButton/AbilityImage"), badge);
                // UpgradeDetails.OnClick -> SelectUpgrade: clicking selects (never deselects).
                if up.is_some() && u.clicked(&format!("{c}/UpgradeButton")) {
                    menus.pick = Some(Pick::Upgrade(path, tier));
                    menus.pick_without_account = false;
                }
            }
        }
        // Paragon card (towers that have one).
        u.set_active(&format!("{UPG}/UpgradeInfo/ParagonContainer"), paragon.is_some() && tt.is_some());
        u.set_active(&format!("{UPG}/UpgradeInfo/ParagonContainer/ParagonPanel"), paragon_panel);
        // SwitchTower / UpdateUi: once the Paragon itself is owned, the Paragon title panel shows and
        // the title and description switch to their Paragon-styled copies (same text).
        let paragon_owned = paragon_panel;
        u.set_active(&format!("{UPG}/TowerInfo/ParagonTitlePanel"), paragon_owned);
        for (normal, styled) in [("TowerTitle", "TowerTitleParagon"), ("TowerDescription", "TowerDescriptionParagon")] {
            u.set_active(&format!("{UPG}/TowerInfo/{normal}"), !paragon_owned);
            u.set_active(&format!("{UPG}/TowerInfo/{styled}"), paragon_owned);
        }
        u.set_text(&format!("{UPG}/TowerInfo/TowerTitleParagon"), &tower_name);
        u.set_text(&format!("{UPG}/TowerInfo/TowerDescriptionParagon"), &description);
        if let Some(pname) = &paragon {
            u.set_sprite(&format!("{PARAGON}/UpgradeButton"), Some("UpgradeContainerParagon"));
            let icon = icon_of(&self.icons, &format!("{id} Paragon"), 3, 0).or_else(|| icon_of(&self.icons, pname, 3, 0));
            u.set_sprite(&format!("{PARAGON}/UpgradeButton/UpgradeIcon"), icon.as_deref());
            u.set_active(&format!("{PARAGON}/UpgradeButton/UpgradeIcon"), icon.is_some());
            u.set_text(&format!("{PARAGON}/UpgradeButton/UpgradeName"), pname);
            u.set_active(&format!("{PARAGON}/SelectedGlowParagon"), menus.pick == Some(Pick::Paragon));
            // PopulateParagon gives the card the base TowerModel's abilities.
            u.set_active(&format!("{PARAGON}/UpgradeButton/AbilityImage"), menus.upgrade_abilities.contains(&format!("{id}-000")));
            if u.clicked(&format!("{PARAGON}/UpgradeButton")) {
                menus.pick = Some(Pick::Paragon);
                menus.pick_without_account = false;
            }
        }

        // Big portrait, name and in-game cost of the picked upgrade (or the base tower).
        let (title, cost, portrait_key) = match menus.pick {
            Some(Pick::Upgrade(path, tier)) => {
                let up = name_of(path, tier);
                let mut key = [b'0'; 3];
                key[path] = b'1' + tier as u8;
                (
                    up.map(|x| menus.loc.get(&x.name).cloned().unwrap_or_else(|| x.name.clone())).unwrap_or_default(),
                    up.map(|x| x.cost),
                    {
                        let key = String::from_utf8(key.to_vec()).unwrap_or_default();
                        tt.and_then(|t| t.look_like.get(&key)).cloned().unwrap_or(key)
                    },
                )
            }
            // SelectedUpgrade.UpdateText writes the Paragon UpgradeModel's cost like any other
            // (nothing hides the cost line for it).
            Some(Pick::Paragon) => (paragon.clone().unwrap_or_default(), tt.and_then(|t| t.paragon.as_ref()).map(|p| p.cost), "Paragon".into()),
            None => (tower_name.clone(), Some(tower_cost), "000".into()),
        };
        u.set_text(&format!("{PORTRAIT}/UpgradeName"), &title);
        u.set_active(&format!("{PORTRAIT}/LayoutGroup/Cost"), cost.is_some());
        // SelectedUpgrade.UpdateText: unlockCost = FormatInt(Math.Round(cost / 5) * 5) (no "$").
        let cost_text = |c: f64| {
            let r = (c / 5.0).round_ties_even() * 5.0;
            crate::tower_xp::format_n0(r)
        };
        u.set_text(&format!("{PORTRAIT}/LayoutGroup/Cost/InGameCostValue"), &cost.map(cost_text).unwrap_or_default());
        // UpdateUi: unlockedObject on for an unlocked tower (every tower here); UpdateText shows its
        // green-outlined text, or the purple one while the Paragon is selected. The acquire button
        // stays off (the upgrade is owned).
        let unlocked = format!("{PORTRAIT}/LayoutGroup/ButtonGroup/Unlocked");
        u.set_active(&unlocked, true);
        let unlocked_text = menus.loc.get("Unlocked").cloned().unwrap_or_else(|| "Unlocked".into());
        for (n, on) in [("UnlockTxt", menus.pick != Some(Pick::Paragon)), ("UnlockParagonTxt", menus.pick == Some(Pick::Paragon))] {
            u.set_active(&format!("{unlocked}/{n}"), on);
            u.set_text(&format!("{unlocked}/{n}"), &unlocked_text);
        }
        u.set_active(&format!("{PORTRAIT}/LayoutGroup/ButtonGroup/UpgradeUnlockButton"), false);
        // UpgradeDetails.SetSelected turns the theme's selected object on; its Animator
        // (UpgradeSelectionPulse, or UpgradeSelectionPulseParagon) loops from then.
        let now = get_time();
        if menus.pick_since.0 != menus.pick {
            menus.pick_since = (menus.pick, now);
        }
        let pulse_t = (now - menus.pick_since.1) as f32;
        match menus.pick {
            Some(Pick::Upgrade(path, tier)) => {
                let glow = format!("{UPG}/UpgradeInfo/UpgradePaths/Path {} Upgrades/Upgrade{tier}/SelectedGlow", path + 1);
                play_looping_at(u, &menus.upgrade_runtime, "UpgradeSelectionPulse", "UpgradeSelectionPulse", &glow, pulse_t);
            }
            Some(Pick::Paragon) => {
                let glow = format!("{PARAGON}/SelectedGlowParagon");
                play_looping_at(u, &menus.upgrade_runtime, "UpgradeSelectionPulseParagon", "UpgradeSelectionPulseParagon", &glow, pulse_t);
            }
            _ => {}
        }
        let tier_portrait = tt.and_then(|t| t.tiers.get(&portrait_key).or_else(|| t.tiers.get("000")))
            .map(|tr| tr.portrait.clone())
            .filter(|p| !p.is_empty() && self.sprites.has(p));
        let portrait = if portrait_key == "Paragon" {
            menus.paragon_portraits.get(&id).filter(|n| self.sprites.has(n)).cloned()
                .or(tier_portrait)
                .or_else(|| portrait_name(&mut self.sprites, &id, &portrait_key, paragon.as_deref()))
        } else {
            tier_portrait.or_else(|| portrait_name(&mut self.sprites, &id, &portrait_key, paragon.as_deref()))
        };
        u.set_sprite(&format!("{PORTRAIT}/Portrait/PortraitImage"), portrait.as_deref());
        u.set_active(&format!("{PORTRAIT}/Portrait/PortraitImage"), portrait.is_some());
        // UpgradeScreen.UpdatePortraitBackground: TowerContainerSpritesAsset.large[towerSet], or
        // large.paragon (TowerSet 0x20) while the Paragon is selected.
        let bg = match (menus.pick, set) {
            (Some(Pick::Paragon), _) => "TowerContainerParagonLarge",
            (_, 2) => "TowerContainerMilitaryLarge",
            (_, 4) => "TowerContainerMAgicLarge",
            (_, 8) => "TowerContainerSupportLarge",
            _ => "TowerContainerPrimaryLarge",
        };
        u.set_sprite(&format!("{PORTRAIT}/Portrait/PortraitBackground"), Some(bg));

        // Previous / next tower (shop order, wrapping).
        let at = towers.iter().position(|&i| i == menus.tower).unwrap_or(0);
        let n = towers.len().max(1);
        if u.clicked(&format!("{UPG}/TowerInfo/NextTower/Button")) {
            if let Some(&t) = towers.get((at + 1) % n) { menus.tower = t; }
            menus.pick = None;
        }
        if u.clicked(&format!("{UPG}/TowerInfo/PrevTower/Button")) {
            if let Some(&t) = towers.get((at + n - 1) % n) { menus.tower = t; }
            menus.pick = None;
        }
        if let Some(f) = menus.fore.as_ref() {
            if f.clicked(&format!("{FORE}/Back/Back")) {
                out.push(MenuAction::Close);
            }
        }

        // UpgradeAnimation's default state (Open: the tower info, portrait, paths and Paragon panel
        // slide in, the path lines fade in to 0.3) plays once as the screen opens and holds its last
        // frame; switching towers doesn't replay it. RRBTD6_UPGRADES_T: autotest time into it.
        // The screenshot harness opens this menu only three frames before capture.
        let open_t = std::env::var("RRBTD6_UPGRADES_T").ok().and_then(|v| v.parse::<f32>().ok())
            .unwrap_or_else(|| if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
                2.0
            } else {
                (now - menus.upgrades_opened) as f32
            });
        // Closing: AnimationIndex 1's any-state transition to Closed (it slides everything out).
        match menus.upgrades_closing {
            Some(since) => crate::frontend::apply_animation(u, &menus.upgrade_runtime, "UpgradeAnimation", "Closed", Some((now - since) as f32)),
            None => crate::frontend::apply_animation(u, &menus.upgrade_runtime, "UpgradeAnimation", "Open", Some(open_t)),
        };
        // (It also turns PurchaseButtons on: the store buttons stay hidden, DEVIATIONS 1.)
        u.set_active(&format!("{UPG}/PurchaseButtons"), false);
        // ParagonPanel's default state (ParagonPanelOpen: the card scales in, the frame fades in)
        // restarts whenever UpdateUi turns the panel on: on opening, or switching from a tower
        // without a Paragon.
        if paragon_panel {
            let since = *menus.paragon_panel_since.get_or_insert(now);
            let t = (open_t - (since - menus.upgrades_opened) as f32).max(0.0);
            crate::frontend::apply_animation(u, &menus.upgrade_runtime, "ParagonPanel", "ParagonPanelOpen", Some(t));
        } else {
            menus.paragon_panel_since = None;
        }

        let mut ctx = Ctx { sprites: &mut self.sprites, fonts: &self.fonts, scale: s, canvas_h, clip: None };
        draw_tree(u, full, &mut ctx);
        if let Some(f) = menus.fore.as_mut() {
            draw_tree(f, full, &mut ctx);
        }

        // UpgradeDetails.OnPointerEnter / Update / OnPointerExit: the bubble shows for the card under
        // the pointer after 0.5 s and hides as soon as the pointer leaves it; selecting doesn't show it.
        let pointer: Vec2 = mouse_position().into();
        let hovered = self.menus.upgrades.as_ref().and_then(|u| {
            let mut cards: Vec<(Pick, String)> = (0..3).flat_map(|p| (0..columns).map(move |t| (Pick::Upgrade(p, t),
                format!("{UPG}/UpgradeInfo/UpgradePaths/Path {} Upgrades/Upgrade{t}", p + 1)))).collect();
            cards.push((Pick::Paragon, PARAGON.to_string()));
            cards.into_iter().find(|(_, c)| u.find(c).is_some_and(|n| n.active) && u.rect(&format!("{c}/UpgradeButton")).is_some_and(|r| r.contains(pointer))).map(|(p, _)| p)
        });
        let now = get_time();
        self.menus.hover = match (hovered, self.menus.hover) {
            (Some(p), Some((q, began, shown))) if p == q => Some((p, began, shown || now - began >= 0.5)),
            (Some(p), _) => Some((p, now, false)),
            (None, _) => None,
        };
        let shown = self.menus.hover.filter(|h| h.2).map(|h| h.0);
        // The bubble shows the hovered upgrade's text (UpgradeModel.LocsKey + " Description").
        let card = match shown {
            Some(Pick::Upgrade(path, tier)) => Some((
                format!("{UPG}/UpgradeInfo/UpgradePaths/Path {} Upgrades/Upgrade{tier}", path + 1), tier == 0,
                name_of(path, tier).map(|x| x.name.clone()).unwrap_or_default(),
            )),
            Some(Pick::Paragon) => Some((PARAGON.to_string(), false, paragon.clone().unwrap_or_default())),
            None => None,
        };
        if let Some((card, first_col, key)) = card {
            let desc = self.menus.loc.get(&format!("{key} Description")).cloned().unwrap_or_default();
            let r = self.menus.upgrades.as_ref().and_then(|u| u.rect(&card));
            let popup = if first_col { self.menus.popup_col1.as_mut() } else { self.menus.popup.as_mut() };
            if let (Some(r), Some(pop), false) = (r, popup, desc.is_empty()) {
                pop.set_text("PopUpDescription", &desc);
                // The prefab's root pivot sits below the bubble, with the Point tip at (-133, +120)
                // from it and the bubble's top edge at +568. When there is no room above the card
                // the bubble goes below it, its point mirrored.
                let cx = (r.x + r.w / 2.0) / s;
                let top = canvas_h - r.y / s;
                let bottom = canvas_h - (r.y + r.h) / s;
                let below = top - 110.0 + 568.0 > canvas_h;
                let at = if below { vec2(cx + 133.0, bottom + 10.0 - 616.0) } else { vec2(cx + 133.0, top - 110.0) };
                if let Some(p) = pop.find_mut("Point") {
                    p.rt.pos.y = if below { 301.0 } else { -125.0 };
                    p.rt.scale.y = if below { -1.0 } else { 1.0 };
                }
                draw_tree(pop, R { min: at, size: Vec2::ZERO }, &mut ctx);
            }
        }
        out
    }
}

/// Keep the original five-card footprint, scaling art, hit boxes and text together.
fn resize_upgrade_rows(tree: &mut Node, previous: usize, columns: usize) {
    for path in 1..=3 {
        let Some(row) = tree.find_mut(&format!("{UPG}/UpgradeInfo/UpgradePaths/Path {path} Upgrades")) else { continue };
        let Some(crate::uitree::Layout::Grid { cell, spacing, .. }) = &row.layout else { continue };
        let width = |count: usize| cell.x * count as f32 + spacing.x * count.saturating_sub(1) as f32;
        let old_scale = width(5) / width(previous);
        let scale = width(5) / width(columns);
        // The opening clip writes the row's X position every frame. Grow the local
        // rect so its scaled edges stay fixed around that animated center.
        row.rt.size.x *= old_scale / scale;
        row.rt.scale *= scale / old_scale;
        row.children.truncate(columns);
        while row.children.len() < columns {
            let Some(mut card) = row.children.first().cloned() else { break };
            card.name = format!("Upgrade{}", row.children.len());
            row.children.push(card);
        }
    }
}

#[cfg(test)]
#[test]
fn extension_rows_fit_more_tiers_without_changing_the_original_layout() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/ui/prefabs");
    let Some(mut tree) = scene(&root.join("UpgradeScreen.json")) else { return };
    let Some(card) = Node::load(&root.join("UpgradeDetails.json")) else { return };
    let path = format!("{UPG}/UpgradeInfo/UpgradePaths/Path 1 Upgrades");
    let row = tree.find_mut(&path).unwrap();
    row.children = vec![card; 5];
    let original = row.rt.clone();
    resize_upgrade_rows(&mut tree, 5, 9);
    let row = tree.find(&path).unwrap();
    let Some(crate::uitree::Layout::Grid { cell, spacing, .. }) = row.layout else { panic!("missing upgrade grid") };
    let width = |n: f32| cell.x * n + spacing.x * (n - 1.0);
    assert_eq!(row.children[8].name, "Upgrade8");
    assert_eq!(row.rt.pos.x, original.pos.x);
    assert!((row.rt.size.x * row.rt.scale.x - original.size.x * original.scale.x).abs() < 0.01);
    assert!((row.rt.scale.x * width(9.0) - width(5.0)).abs() < 0.01);
    assert_eq!(row.rt.scale.x, row.rt.scale.y);
    resize_upgrade_rows(&mut tree, 9, 5);
    let row = tree.find(&path).unwrap();
    assert_eq!(row.children.len(), 5);
    assert!((row.rt.size.x - original.size.x).abs() < 0.01);
    assert!((row.rt.pos.x - original.pos.x).abs() < 0.01);
    assert!((row.rt.scale.x - original.scale.x).abs() < 0.001);
}

/// MonkeyPortraits sprite for a tier key ("300") or the paragon.
pub(crate) fn portrait_name(sprites: &mut Sprites, id: &str, key: &str, paragon: Option<&str>) -> Option<String> {
    let mut names = vec![format!("{key}-{id}"), format!("{key}-{}{}", id.get(..1).unwrap_or(""), id.get(1..).unwrap_or("").to_lowercase())];
    if key == "Paragon" {
        names = vec![format!("Paragon-{}", paragon.unwrap_or("").replace(' ', ""))];
    }
    names.into_iter().find(|n| sprites.get(n).is_some())
}

/// Label ("3-0-0", "Level 3", "5-5-5") and portrait sprite name for a Monkey Star tower.
pub(crate) fn monkey_star_info(
    sprites: &mut Sprites,
    game: &Game,
    t: &crate::game::Tower,
    paragon_portraits: Option<&HashMap<String, String>>,
    loc_get: &dyn Fn(&str) -> String,
) -> (String, Option<String>) {
    let id = &game.tower_defs[t.def].0;
    let is_hero = game.hero_def(t.def).is_some();
    let info_text = if is_hero {
        loc_get("Loot.InstaRank.Description").replace("{0}", &t.tiers[0].to_string())
    } else if t.paragon.is_some() {
        "5-5-5".to_string()
    } else {
        format!("{}-{}-{}", t.tiers[0], t.tiers[1], t.tiers[2])
    };
    let pdef = game.tower_tiers[t.def].as_ref().and_then(|x| x.paragon.as_ref());
    let paragon_portrait = t.paragon.as_ref().and_then(|(_, pt)| {
        Some(pt.portrait.clone()).filter(|s| !s.is_empty() && sprites.get(s).is_some())
            .or_else(|| pdef.map(|p| p.portrait.clone()).filter(|s| !s.is_empty() && sprites.get(s).is_some()))
            .or_else(|| paragon_portraits.and_then(|m| m.get(id)).cloned().filter(|s| sprites.get(s).is_some()))
            .or_else(|| portrait_name(sprites, id, "Paragon", pdef.map(|p| p.name.as_str())))
    });
    let hero_portrait = is_hero.then(|| {
        (1..=t.tiers[0]).rev().map(|l| format!("{id}PortraitLvl{l}"))
            .chain(std::iter::once(format!("{id}Portrait")))
            .find(|n| sprites.get(n).is_some())
    }).flatten();
    let model_portrait = game.tier_of(t).map(|x| x.portrait.clone()).filter(|p| !p.is_empty() && sprites.get(p).is_some());
    let top = (0..3).max_by_key(|&k| (t.tiers[k], 2 - k)).unwrap_or(0);
    let mut key = [b'0'; 3];
    key[top] = b'0' + t.tiers[top].min(5);
    let key_str = std::str::from_utf8(&key).unwrap_or("000");
    let icon = paragon_portrait
        .or(hero_portrait)
        .or(model_portrait)
        .or_else(|| portrait_name(sprites, id, key_str, None))
        .or_else(|| portrait_name(sprites, id, "000", None));
    (info_text, icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defeat_in_keeps_panel_and_children_visible() {
        let root = std::path::Path::new("../local_extracted");
        if !root.join("ui/prefabs/DefeatUI.json").exists() { return; }
        let mut n = scene(&root.join("ui/prefabs/DefeatUI.json")).unwrap();
        let pristine = n.clone();
        let data: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("ui/runtime/DefeatUI.json")).unwrap()
        ).unwrap();
        reset_animated(&mut n, &pristine, &data, "Defeat");
        crate::frontend::apply_animation(&mut n, &data, "Defeat", "DefeatIn", Some(1.5));
        for path in [
            "Canvas",
            "Canvas/DefeatPanel",
            "Canvas/DefeatPanel/Lightbox",
            "Canvas/DefeatPanel/Container",
            "Canvas/DefeatPanel/Container/Background",
            "Canvas/DefeatPanel/TitleImage",
        ] {
            let node = n.find(path).unwrap_or_else(|| panic!("missing {path}"));
            assert!(node.active, "{path} inactive");
            assert!(node.rt.scale.x.abs() > 0.1 && node.rt.scale.y.abs() > 0.1, "{path} collapsed scale");
        }
    }

    #[test]
    fn pause_open_animation_settles_bg_and_info_panel_at_full_scale() {
        let root = std::path::Path::new("../local_extracted");
        if !root.join("ui/prefabs/PauseScreen.json").exists() { return; }
        let mut p = scene(&root.join("ui/prefabs/PauseScreen.json")).unwrap();
        let data: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("ui/runtime/PauseScreenUI.json")).unwrap()
        ).unwrap();
        assert!(crate::frontend::apply_animation(&mut p, &data, "PauseAnimation", "Open", Some(0.5)));
        for path in ["Canvas/PauseMenuPanel/Bg", "Canvas/PauseMenuPanel/InfoPanel"] {
            let node = p.find(path).unwrap_or_else(|| panic!("missing {path}"));
            assert!(node.active, "{path} inactive");
            assert!((node.rt.scale.x - 1.0).abs() < 0.01 && (node.rt.scale.y - 1.0).abs() < 0.01, "{path} scale={:?}", node.rt.scale);
        }
    }

    #[test]
    fn defeat_dizzy_spin_rotates_both_spirals() {
        let root = std::path::Path::new("../local_extracted");
        if !root.join("ui/prefabs/DefeatUI.json").exists() { return; }
        let mut n = scene(&root.join("ui/prefabs/DefeatUI.json")).unwrap();
        let data: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("ui/runtime/DefeatUI.json")).unwrap()
        ).unwrap();
        let spin_len = end_clip_len(&data, "DizzySpinAnimation", "spin");
        assert!(spin_len > 1.0);
        crate::frontend::apply_animation(&mut n, &data, "DizzySpinAnimation", "spin", Some(spin_len * 0.5));
        for path in ["Canvas/DefeatPanel/Container/Monkey/spiral1", "Canvas/DefeatPanel/Container/Monkey/spiral2"] {
            let rot = n.find(path).unwrap_or_else(|| panic!("missing {path}")).rt.rot;
            assert!(rot > 90.0 && rot < 270.0, "{path} rot={rot}");
        }
    }

    #[test]
    fn directed_spikes_aliases_smart_spikes_loc() {
        let root = std::path::Path::new("../local_extracted");
        if !root.join("text/English.xml").exists() { return; }
        let loc = load_loc(&root.join("text/English.xml"));
        assert_eq!(loc.get("Directed Spikes").map(String::as_str), Some("Smart Spikes"));
        assert!(loc.get("Directed Spikes Description").is_some_and(|d| !d.is_empty()));
    }
}

//! The startup sequence: our own splash (in place of the Ninja Kiwi one, see DEVIATIONS.md), the
//! initial loading screen (InitialLoadingUI) and the title screen (TitleScreenUI): a perspective
//! world of 2D sprites behind a canvas with Start, our name where the BTD6 logo was.
//! Advanced > Skip Startup Screen goes straight to the main menu.
use crate::frontend::{apply_animation, curve_value};
use crate::hud::Hud;
use crate::uitree::{draw_tree, Ctx, Node, R, Rt};
use macroquad::prelude::*;
use serde_json::Value;
use std::path::Path;

/// The splash: seconds shown, and of that the fade in and the fade out.
const SPLASH_TIME: f64 = 3.0;
const SPLASH_FADE: f64 = 0.4;
/// The website's main colour (website/public/styles.css --bg).
const BRAND_BLUE: Color = Color::new(0x2f as f32 / 255.0, 0x80 as f32 / 255.0, 0xf5 as f32 / 255.0, 1.0);
const BRAND_TITLE: &str = "RUST TD6";
const BRAND_TAGLINE: &str = "Built to Go Further.";
/// Under the logo: the game's own "Welcome Body" text.
const BRAND_WELCOME: &str = "Welcome To";
const BRAND_SUBTEXT: &str = "An Epic Adventure of Monkeys vs Bloons";
const BRAND_SUB: &str = "Unofficial client.";
const BRAND_NOTICE: [&str; 2] = ["BTD6 and all of its assets are owned by Ninja Kiwi.", "Ninja Kiwi does not endorse this project."];

thread_local! {
    /// Comic Sans (bold, regular) from the system's fonts, loaded once; None: macroquad's own.
    static BRAND_FONTS: std::cell::OnceCell<(Option<Font>, Option<Font>)> = const { std::cell::OnceCell::new() };
}

fn brand_fonts() -> (Option<Font>, Option<Font>) {
    BRAND_FONTS.with(|f| f.get_or_init(|| {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let load = |names: &[String]| names.iter().find_map(|p| std::fs::read(p).ok()).and_then(|b| load_ttf_font_from_bytes(&b).ok());
        let paths = |win: &str, mac: &str, linux: &[&str]| {
            let mut v = vec![format!("{windir}\\Fonts\\{win}"), format!("/System/Library/Fonts/Supplemental/{mac}"), format!("/Library/Fonts/{mac}")];
            v.extend(linux.iter().map(|l| format!("/usr/share/fonts/truetype/msttcorefonts/{l}")));
            v
        };
        let bold = load(&paths("comicbd.ttf", "Comic Sans MS Bold.ttf", &["Comic_Sans_MS_Bold.ttf", "comicbd.ttf"]));
        let regular = load(&paths("comic.ttf", "Comic Sans MS.ttf", &["Comic_Sans_MS.ttf", "comic.ttf"]));
        (bold.clone().or(regular.clone()), regular.or(bold))
    }).clone())
}

/// assets/brand/rusttd6-wordmark-640.png (640 x 115): the name as the splash and title draw it.
const WORDMARK_PNG: &[u8] = include_bytes!("../../assets/brand/rusttd6-wordmark-640.png");
const WORDMARK_ASPECT: f32 = 640.0 / 115.0;
thread_local! {
    static WORDMARK: std::cell::OnceCell<Texture2D> = const { std::cell::OnceCell::new() };
}

/// The wordmark, white, `w` x `h` at (x, y), faded by `alpha`.
fn draw_wordmark(x: f32, y: f32, w: f32, h: f32, alpha: f32) {
    let tex = WORDMARK.with(|t| t.get_or_init(|| {
        let tex = Texture2D::from_image(&Image::from_file_with_format(WORDMARK_PNG, Some(ImageFormat::Png)).expect("wordmark png"));
        tex.set_filter(FilterMode::Linear);
        tex
    }).clone());
    draw_texture_ex(&tex, x, y, Color::new(1.0, 1.0, 1.0, alpha), DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
}

/// assets/brand/splash-4k.jpg (3840 x 2160): the RustTD6 channel banner (the owner's, 2026-12-18), the
/// whole splash. It covers the window (cropped to keep its aspect), with the Ninja Kiwi notice small at
/// the bottom. Scaled once on the CPU to the size it is drawn at (a 4K texture drawn small with linear
/// filtering would shimmer its thin grid lines).
const SPLASH_JPG: &[u8] = include_bytes!("../../assets/brand/splash-4k.jpg");
thread_local! {
    static SPLASH: std::cell::OnceCell<Option<Texture2D>> = const { std::cell::OnceCell::new() };
}

fn draw_splash_banner(w: f32, h: f32, alpha: f32) {
    let tex = SPLASH.with(|t| t.get_or_init(|| {
        let img = image::load_from_memory_with_format(SPLASH_JPG, image::ImageFormat::Jpeg).ok()?;
        let scale = (w / img.width() as f32).max(h / img.height() as f32).min(1.0);
        let (sw, sh) = (((img.width() as f32 * scale).round() as u32).max(1), ((img.height() as f32 * scale).round() as u32).max(1));
        let img = if scale < 1.0 { img.resize_exact(sw, sh, image::imageops::FilterType::Triangle) } else { img }.to_rgba8();
        let tex = Texture2D::from_rgba8(img.width() as u16, img.height() as u16, &img);
        tex.set_filter(FilterMode::Linear);
        Some(tex)
    }).clone());
    let Some(tex) = tex else {
        let bw = (w * 0.7).min(h * 1.6);
        draw_brand(Rect::new((w - bw) * 0.5, h * 0.3, bw, h * 0.4), alpha);
        return;
    };
    let (tw, th) = (tex.width(), tex.height());
    let scale = (w / tw).max(h / th);
    let (dw, dh) = (tw * scale, th * scale);
    draw_texture_ex(&tex, (w - dw) * 0.5, (h - dh) * 0.5, Color::new(1.0, 1.0, 1.0, alpha), DrawTextureParams { dest_size: Some(vec2(dw, dh)), ..Default::default() });
    let (_, regular) = brand_fonts();
    let size = BRAND_NOTICE.iter().map(|t| fit_text(regular.as_ref(), t, w * 0.9, h * 0.022)).fold(f32::MAX, f32::min);
    for (i, line) in BRAND_NOTICE.iter().enumerate() {
        let m = measure_text(line, regular.as_ref(), size as u16, 1.0);
        let y = h - size * (2.6 - 1.3 * i as f32);
        draw_text_ex(line, (w - m.width) * 0.5, y, TextParams { font: regular.as_ref(), font_size: size as u16, color: Color::new(1.0, 1.0, 1.0, 0.8 * alpha), ..Default::default() });
    }
}

fn fit_text(font: Option<&Font>, text: &str, width: f32, max: f32) -> f32 {
    let w = measure_text(text, font, 100, 1.0).width.max(1.0);
    (100.0 * width / w).min(max).max(1.0)
}

/// The splash: the name, "Unofficial client." and the notice, centred in `r` and as large as
/// fit, white at `alpha`.
fn draw_brand(r: Rect, alpha: f32) {
    let (bold, regular) = brand_fonts();
    let title = (r.w * 0.9 / WORDMARK_ASPECT).min(r.h * 0.3);     // the wordmark's height
    let sub = fit_text(regular.as_ref(), BRAND_SUB, r.w * 0.9, title * 0.3);
    let notice = BRAND_NOTICE.iter().map(|t| fit_text(regular.as_ref(), t, r.w * 0.95, title * 0.17)).fold(f32::MAX, f32::min);
    let lines = [(BRAND_TITLE, bold.as_ref(), title), (BRAND_SUB, regular.as_ref(), sub), (BRAND_NOTICE[0], regular.as_ref(), notice), (BRAND_NOTICE[1], regular.as_ref(), notice)];
    let gap = |size: f32| size * 1.15;
    let total: f32 = lines.iter().map(|l| gap(l.2)).sum::<f32>() + sub * 0.3;
    let mut y = r.y + (r.h - total) * 0.5;
    for (i, (text, font, size)) in lines.into_iter().enumerate() {
        if i == 0 {
            let w = size * WORDMARK_ASPECT;
            draw_wordmark(r.x + (r.w - w) * 0.5, y + (gap(size) - size) * 0.5, w, size, alpha);
            y += gap(size);
            continue;
        }
        if i == 2 {
            y += sub * 0.3;
        }
        let dims = measure_text(text, font, size.round() as u16, 1.0);
        let base = y + dims.offset_y + (gap(size) - dims.height) * 0.5;
        draw_text_ex(text, r.x + (r.w - dims.width) * 0.5, base, TextParams { font, font_size: size.round() as u16, color: Color::new(1.0, 1.0, 1.0, alpha), ..Default::default() });
        y += gap(size);
    }
}

/// A rounded panel of the brand blue (one fan, no overlaps, so it fades evenly).
fn draw_panel(x: f32, y: f32, w: f32, h: f32, alpha: f32) {
    let color = Color { a: alpha, ..BRAND_BLUE };
    let rad = (h * 0.25).min(w * 0.5);
    let mut vertices = vec![Vertex::new(x + w * 0.5, y + h * 0.5, 0.0, 0.0, 0.0, color)];
    for (k, (cx, cy)) in [(x + w - rad, y + h - rad), (x + rad, y + h - rad), (x + rad, y + rad), (x + w - rad, y + rad)].into_iter().enumerate() {
        for j in 0..=8 {
            let a = (k as f32 + j as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            vertices.push(Vertex::new(cx + rad * a.cos(), cy + rad * a.sin(), 0.0, 0.0, 0.0, color));
        }
    }
    let n = vertices.len() as u16 - 1;
    let indices = (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// The title's logo, centred in `r` (the BTD6 logo's box): one rounded panel of the brand blue holding the
/// wordmark in white and under it the tagline in the game's own title font (Luckiest Guy).
fn draw_logo(r: Rect, alpha: f32, fonts: &crate::ui::Fonts) {
    let th = (r.w / (WORDMARK_ASPECT + 0.9)).min(r.h / 1.7) * 0.85;
    let tw = th * WORDMARK_ASPECT;
    let (pad_x, pad_y) = (th * 0.45, th * 0.35);
    let w = tw + pad_x * 2.0;
    let font = "Btd6FontTitleSDF";
    let mut size = th * 0.46;
    let text_w = fonts.line_size(font, BRAND_TAGLINE, size, 0.0).x;
    if text_w > w - pad_x * 1.4 {
        size *= (w - pad_x * 1.4) / text_w;
    }
    // One panel holding both: the wordmark, then the tagline right under it.
    let tag_h = size * 1.25;
    let lift = size * 0.3;      // air between the wordmark and the tagline, and more under it
    let h = pad_y + th + lift + tag_h + pad_y * 1.1;
    let (x, y) = (r.x + (r.w - w) * 0.5, r.y + (r.h - h) * 0.5);
    draw_panel(x, y, w, h, alpha);
    draw_wordmark(x + pad_x, y + pad_y, tw, th, alpha);
    let rect = Rect::new(x, y + pad_y + th + lift, w, tag_h);
    fonts.draw(font, &crate::ui::TextBox { gradient: None, text: BRAND_TAGLINE, rect, size,
        color: Color::new(1.0, 1.0, 1.0, alpha), h_align: 2, v_align: 512, style: &crate::ui::TmpStyle::default(), bold: false, spacing: 0.0 });
}

/// The two texts the title screen's world has around its logo: TitleScreenBg/Monkeys/Text/WelcomeText ("Welcome Title
/// Partial") and SubText ("Welcome Body", "An Epic Adventure of Monkeys vs Bloons"), world-space TextMeshPro in
/// Btd6FontTitleSDFOutlineBlack_WorldSpace (face dilate 0.2, outline 0.25, black underlay offset (0, -0.4) dilate 0.4).
/// Positions and scales are the prefab's (ui/prefabs/TitleScreenUI.json), relative to the BTD6Logo sprite
/// (centre x -4.1 in Monkeys' space; the texts are at x 0): WelcomeText at (0, 87), scale 0.348, font size 34;
/// SubText at (0, -52.6), scale 0.3, font size 34 (auto-size 20..34 in a 500 x 64 box; one line of ours fits at 34).
/// `r`: the logo's box on screen, `unit`: screen pixels per world unit (box width / the sprite's 153.89 units).
fn draw_title_texts(r: Rect, unit: f32, alpha: f32, fonts: &crate::ui::Fonts) {
    let font = "Btd6FontTitleSDF";
    let style = crate::ui::TmpStyle {
        outline_width: 0.25, face_dilate: 0.2, ratio_a: 0.8333, ratio_c: 0.5104,
        underlay: Some((Color::new(0.0, 0.0, 0.0, alpha), vec2(0.0, -0.4), 0.4, 0.0)),
        outline: Color::new(0.0, 0.0, 0.0, alpha), ..Default::default()
    };
    let centre = vec2(r.x + r.w * 0.5, r.y + r.h * 0.5);
    // Auto-sizing as the prefab has it (m_enableAutoSizing, font size 34 down to the minimum): the largest size whose
    // wrapped text fits the box.
    for (text, dy, scale, box_size, min_size) in [(BRAND_WELCOME, 87.0, 0.348, vec2(382.59, 77.17), 30.0), (BRAND_SUBTEXT, -52.6, 0.3, vec2(500.0, 64.0), 20.0)] {
        let mut canvas_size = min_size;
        let mut s = 34.0_f32;
        while s >= min_size {
            let wrapped = fonts.wrap(font, text, s, 0.0, box_size.x);
            if fonts.line_size(font, &wrapped, s, 0.0).y <= box_size.y { canvas_size = s; break; }
            s -= 0.5;
        }
        let wrapped = fonts.wrap(font, text, canvas_size, 0.0, box_size.x);
        let c = vec2(centre.x + 4.1 * unit, centre.y - dy * unit);
        let size = vec2(box_size.x * scale * unit, box_size.y * scale * unit);
        fonts.draw(font, &crate::ui::TextBox { gradient: None, text: &wrapped, rect: Rect::new(c.x - size.x * 0.5, c.y - size.y * 0.5, size.x, size.y), size: canvas_size * scale * unit,
            color: Color::new(1.0, 1.0, 1.0, alpha), h_align: 2, v_align: 512, style: &style, bold: false, spacing: 0.0 });
    }
}

const TITLE_UI: &str = "Canvas/ScreenBoxer/TitleScreen";
/// TitleScreen.SkipTitleAnimClicked: Animator.Play(state, 0, normalizedTime).
const SKIP_UI: f32 = 0.83;
const SKIP_BG: f32 = 0.63;
/// TitleScreen.TransitionToMainMenu: AudioFactory.FadeMusic(2).
pub const MUSIC_FADE: f64 = 2.0;

/// Only assets used by the title world and its own controls, including those
/// revealed partway through the opening. Other menu pages remain lazy.
pub(crate) fn title_sprites(root: &Path) -> Vec<String> {
    fn visit(node: &Value, path: &str, names: &mut Vec<String>) {
        let path = if path.is_empty() { node["name"].as_str().unwrap_or("").to_owned() }
            else { format!("{path}/{}", node["name"].as_str().unwrap_or("")) };
        for component in node["comps"].as_array().into_iter().flatten() {
            let world = path.starts_with("TitleScreenBg") && component["type"] == "SpriteRenderer";
            let ui = path.starts_with(TITLE_UI) && component["type"] == "Image";
            if (world || ui)
                && let Some(name) = component["sprite"].as_str() { names.push(name.to_owned()); }
        }
        for child in node["children"].as_array().into_iter().flatten() { visit(child, &path, names); }
    }
    let data = std::fs::read_to_string(root.join("ui/prefabs/TitleScreenUI.json")).ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or_default();
    let mut names = Vec::new();
    for child in data["children"].as_array().into_iter().flatten() { visit(child, "", &mut names); }
    names.sort(); names.dedup(); names
}

struct Scene {
    node: Node,
    runtime: Value,
}

impl Scene {
    fn load(root: &Path, name: &str, keep: Option<&str>) -> Option<Self> {
        let json: Value = serde_json::from_str(&std::fs::read_to_string(root.join(format!("ui/prefabs/{name}.json"))).ok()?).ok()?;
        let mut node = Node::from_json(&json);
        // Only the canvas is a UI tree; world roots (camera, sprites) are drawn separately.
        if let Some(keep) = keep {
            node.children.retain(|c| c.name == keep);
        }
        for c in &mut node.children {
            c.rt = Rt::default();
        }
        node.hide_named(&["Jewel", "JewelIcon"]);
        let runtime = serde_json::from_str(&std::fs::read_to_string(root.join(format!("ui/runtime/{name}.json"))).ok()?).ok()?;
        Some(Self { node, runtime })
    }
    fn clip_length(&self, controller: &str, clip: &str) -> f32 {
        self.runtime["animators"].as_array().into_iter().flatten().filter(|a| a["controller"] == controller)
            .flat_map(|a| a["clips"].as_array().into_iter().flatten()).find(|c| c["name"] == clip)
            .map(|c| (c["stop"].as_f64().unwrap_or(0.0) - c["start"].as_f64().unwrap_or(0.0)) as f32).unwrap_or(0.0)
    }
    /// Plays `clip` at `t`; looping clips wrap.
    fn play(&mut self, controller: &str, clip: &str, t: f32, looped: bool) -> bool {
        let len = self.clip_length(controller, clip).max(0.001);
        let t = if looped { t.rem_euclid(len) } else { t };
        apply_animation(&mut self.node, &self.runtime, controller, clip, Some(t))
    }
    fn draw(&mut self, hud: &mut Hud) {
        let scale = Hud::canvas_scale();
        let canvas = vec2(screen_width() / scale, screen_height() / scale);
        let mut ctx = Ctx { sprites: &mut hud.sprites, fonts: &hud.fonts, scale, canvas_h: canvas.y, clip: None };
        draw_tree(&mut self.node, R { min: Vec2::ZERO, size: canvas }, &mut ctx);
    }
}

// ---- The title screen's sprite world -----------------------------------------------------------

struct Sprite {
    name: String,
    color: [f32; 4],
    layer: i64,
    order: i64,
    pivot: Vec2,
    /// World units (sprite pixels / pixels per unit).
    size: Vec2,
}

/// CustomMoveAnimator: localPosition = home + lerp(startOffset, endOffset, curve(t)).
struct Mover {
    keys: Vec<[f32; 4]>,
    duration: f32,
    speed: f32,
    looped: bool,
    start: Vec3,
    end: Vec3,
    home: Option<Vec3>,
    elapsed: f32,
    playing: bool,
}

struct World {
    name: String,
    active: bool,
    pos: Vec3,
    rot: Quat,
    scale: Vec3,
    sprite: Option<Sprite>,
    mover: Option<Mover>,
    children: Vec<World>,
}

fn v3(v: &Value, d: f32) -> Vec3 {
    let f = |i: usize| v[i].as_f64().map(|x| x as f32).unwrap_or(d);
    vec3(f(0), f(1), f(2))
}

impl World {
    fn from_json(v: &Value) -> Self {
        let t = &v["transform"];
        let rot = t["rot"].as_array().filter(|a| a.len() == 4)
            .map(|a| Quat::from_xyzw(a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32,
                a[2].as_f64().unwrap_or(0.0) as f32, a[3].as_f64().unwrap_or(1.0) as f32)).unwrap_or(Quat::IDENTITY);
        let comps = v["comps"].as_array().cloned().unwrap_or_default();
        let sprite = comps.iter().find(|c| c["type"] == "SpriteRenderer" && c["enabled"] != false).and_then(|c| {
            let ppu = c["ppu"].as_f64()? as f32;
            Some(Sprite {
                name: c["sprite"].as_str()?.to_owned(),
                color: [0, 1, 2, 3].map(|i| c["color"][i].as_f64().unwrap_or(1.0) as f32),
                layer: c["layer"].as_i64().unwrap_or(0),
                order: c["order"].as_i64().unwrap_or(0),
                pivot: vec2(c["pivot"][0].as_f64().unwrap_or(0.5) as f32, c["pivot"][1].as_f64().unwrap_or(0.5) as f32),
                size: vec2(c["rect"][0].as_f64()? as f32, c["rect"][1].as_f64()? as f32) / ppu,
            })
        });
        let mover = comps.iter().find(|c| c["type"] == "CustomMoveAnimator" && c["enabled"] != false).map(|c| Mover {
            keys: c["curve"]["keys"].as_array().into_iter().flatten()
                .map(|k| [0, 1, 2, 3].map(|i| k[i].as_f64().unwrap_or(0.0) as f32)).collect(),
            duration: c["duration"].as_f64().unwrap_or(1.0).max(1e-4) as f32,
            speed: c["speedMultiplier"].as_f64().unwrap_or(1.0) as f32,
            looped: c["loop"] != 0,
            start: v3(&c["startOffset"], 0.0),
            end: v3(&c["endOffset"], 0.0),
            home: None,
            elapsed: 0.0,
            playing: c["isPlaying"] != 0,
        });
        Self {
            name: v["name"].as_str().unwrap_or("").to_owned(),
            active: v["active"] != false,
            pos: v3(&t["pos"], 0.0),
            rot,
            scale: v3(&t["scale"], 1.0),
            sprite,
            mover,
            children: v["children"].as_array().into_iter().flatten().map(World::from_json).collect(),
        }
    }

    fn find_mut(&mut self, path: &str) -> Option<&mut World> {
        let mut n = self;
        for part in path.split('/').filter(|p| !p.is_empty()) {
            n = n.children.iter_mut().find(|c| c.name == part)?;
        }
        Some(n)
    }

    fn actor_matrix(&self, path: &str) -> Option<Mat4> {
        if !self.active { return None; }
        let mut node = self;
        let mut matrix = Mat4::from_scale_rotation_translation(node.scale, node.rot, node.pos);
        for name in path.split('/') {
            node = node.children.iter().find(|c| c.name == name && c.active)?;
            matrix *= Mat4::from_scale_rotation_translation(node.scale, node.rot, node.pos);
        }
        Some(matrix)
    }

    /// CustomAnimationComponent.Update: elapsed += dt / duration * speed; looping wraps (Repeat).
    fn tick(&mut self, dt: f32, parent_active: bool) {
        let active = parent_active && self.active;
        if let Some(m) = &mut self.mover {
            if !active {
                // resetOnEnable: starts over when shown again.
                m.elapsed = 0.0;
            } else if m.playing {
                let home = *m.home.get_or_insert(self.pos);
                m.elapsed += dt / m.duration * m.speed;
                if m.looped || m.elapsed <= 1.0 {
                    let t = if m.looped { m.elapsed.rem_euclid(1.0) } else { m.elapsed };
                    let k = hermite(&m.keys, t).clamp(0.0, 1.0);
                    self.pos = home + m.start + (m.end - m.start) * k;
                } else {
                    self.pos = home + m.end;
                }
            }
        }
        for c in &mut self.children {
            c.tick(dt, active);
        }
    }

    fn collect<'a>(&'a self, parent: Mat4, out: &mut Vec<(&'a Sprite, Mat4)>) {
        if !self.active {
            return;
        }
        let m = parent * Mat4::from_scale_rotation_translation(self.scale, self.rot, self.pos);
        if let Some(s) = &self.sprite {
            out.push((s, m));
        }
        for c in &self.children {
            c.collect(m, out);
        }
    }
}

/// Unity's AnimationCurve between keys (cubic Hermite); clamped outside.
fn hermite(keys: &[[f32; 4]], t: f32) -> f32 {
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return 0.0 };
    if t <= first[0] { return first[1]; }
    if t >= last[0] { return last[1]; }
    let i = keys.windows(2).position(|w| t >= w[0][0] && t <= w[1][0]).unwrap_or(0);
    let (a, b) = (keys[i], keys[i + 1]);
    let dt = (b[0] - a[0]).max(1e-6);
    let s = (t - a[0]) / dt;
    let (s2, s3) = (s * s, s * s * s);
    (2.0 * s3 - 3.0 * s2 + 1.0) * a[1] + (s3 - 2.0 * s2 + s) * a[3] * dt + (-2.0 * s3 + 3.0 * s2) * b[1] + (s3 - s2) * b[2] * dt
}

/// Unity Transform.localEulerAngles (degrees): Z, then X, then Y.
fn euler(v: Vec3) -> Quat {
    let r = v * (std::f32::consts::PI / 180.0);
    Quat::from_rotation_y(r.y) * Quat::from_rotation_x(r.x) * Quat::from_rotation_z(r.z)
}

/// Applies one clip of the background Animator to the world at `t` (Transform position, euler
/// rotation and scale, GameObject active, SpriteRenderer alpha).
fn animate_world(world: &mut World, data: &Value, clip: &str, t: f32) -> bool {
    let Some(state) = data["animators"].as_array().into_iter().flatten().filter(|a| a["controller"] == "TitleScreenBg")
        .flat_map(|a| a["clips"].as_array().into_iter().flatten()).find(|c| c["name"] == clip) else { return true };
    let stop = state["stop"].as_f64().unwrap_or(0.0) as f32;
    let t = t.min(stop);
    for b in state["bindings"].as_array().into_iter().flatten() {
        let Some(path) = b["path"].as_str() else { continue };
        let Some(n) = world.find_mut(path.strip_prefix("TitleScreenBg").unwrap_or(path)) else { continue };
        let channel = |i: usize| curve_value(&b["curves"][i], t)
            .or_else(|| b["end"][i].as_f64().map(|v| v as f32));
        match (b["type"].as_i64(), b["attribute"].as_i64(), b["property"].as_str()) {
            (Some(4), Some(1), _) => n.pos = vec3(channel(0).unwrap_or(n.pos.x), channel(1).unwrap_or(n.pos.y), channel(2).unwrap_or(n.pos.z)),
            (Some(4), Some(3), _) => n.scale = vec3(channel(0).unwrap_or(n.scale.x), channel(1).unwrap_or(n.scale.y), channel(2).unwrap_or(n.scale.z)),
            (Some(4), Some(4), _) => n.rot = euler(vec3(channel(0).unwrap_or(0.0), channel(1).unwrap_or(0.0), channel(2).unwrap_or(0.0))),
            (Some(1), _, Some("m_IsActive")) => if let Some(v) = channel(0) { n.active = v > 0.5 },
            (_, _, Some("m_Color.a")) => if let (Some(v), Some(s)) = (channel(0), n.sprite.as_mut()) { s.color[3] = v },
            _ => {}
        }
    }
    t >= stop
}

pub(crate) struct Title {
    ui: Scene,
    world: World,
    /// The camera's vertical field of view (degrees).
    fov: f32,
    began: f64,
    /// Seconds into the open animations (skippable).
    skip: Option<(f64, f32, f32)>,
    closing: Option<f64>,
    last: f64,
    plane: Option<(crate::anim::AnimModel, crate::anim::Shaders)>,
    trace_frames: bool,
    root: std::path::PathBuf,

}

impl Title {
    fn load(root: &Path, version: &str, _player: Option<&str>, plane: Option<crate::anim::AnimModel>) -> Option<Self> {
        let local_name=crate::local_profile::get(root).name;
        let player=Some(local_name.as_str());
        let mut ui = Scene::load(root, "TitleScreenUI", Some("Canvas"))?;
        let json: Value = serde_json::from_str(&std::fs::read_to_string(root.join("ui/prefabs/TitleScreenUI.json")).ok()?).ok()?;
        let roots = json["children"].as_array()?;
        let world = World::from_json(roots.iter().find(|r| r["name"] == "TitleScreenBg")?);
        let fov = roots.iter().find(|r| r["name"] == "Camera")
            .and_then(|c| c["comps"].as_array()?.iter().find(|x| x["type"] == "Camera")?["fov"].as_f64()).unwrap_or(60.0) as f32;
        // TitleScreen.Start / SetPlayerInfo.
        ui.node.set_text(&format!("{TITLE_UI}/BuildInfo"), version);
        ui.node.set_text(&format!("{TITLE_UI}/PlayerId"), "");
        ui.node.set_active(&format!("{TITLE_UI}/iCloudInfo"), false);
        ui.node.set_active(&format!("{TITLE_UI}/PlayerInfo"), true);
        ui.node.set_active(&format!("{TITLE_UI}/PlayerInfo/LoginButton"), false);
        ui.node.set_active(&format!("{TITLE_UI}/PlayerInfo/PlayerNameTxt"), player.is_some());
        ui.node.set_text(&format!("{TITLE_UI}/PlayerInfo/PlayerNameTxt"), player.unwrap_or(""));
        ui.node.set_active(&format!("{TITLE_UI}/LoadingSpinner"), false);
        Some(Self { root: root.to_owned(), ui, world, fov, began: get_time(), skip: None, closing: None, last: get_time(), plane: plane.map(|p| (p, crate::anim::Shaders::new())), trace_frames: std::env::var_os("RRBTD6_STARTUP_FRAME_TRACE").is_some() })
    }

    fn draw_plane(actor: &mut Option<(crate::anim::AnimModel, crate::anim::Shaders)>, began: f64, fov: f32, matrix: Mat4) {
        let Some((plane, shaders)) = actor else { return };
        let clip = plane.idle_clip();
        let (mut meshes, mut outlines) = plane.meshes(clip, (get_time() - began) as f32, [0.0; 3], 0.0, 0.7, false, None);
        let normal_matrix = matrix.inverse().transpose();
        let flip = |p: Vec3| vec3(p.x, p.y, -p.z);
        for mesh in meshes.iter_mut().chain(outlines.iter_mut()) {
            for vertex in &mut mesh.vertices {
                vertex.position = flip(matrix.transform_point3(flip(vertex.position)));
                let normal = flip(normal_matrix.transform_vector3(flip(vertex.normal.truncate()))).normalize_or_zero();
                vertex.normal = normal.extend(vertex.normal.w * matrix.x_axis.truncate().length());
            }
        }
        set_camera(&Camera3D { position: Vec3::ZERO, target: vec3(0.0, 0.0, -1.0), up: Vec3::Y,
            fovy: fov.to_radians(), aspect: Some(screen_width() / screen_height()),
            z_near: 0.01, z_far: 2000.0, ..Default::default() });
        shaders.forward = vec3(0.0, 0.0, -1.0);
        crate::anim::draw_meshes(shaders, &[&outlines], &[&meshes]);
        set_default_camera();
    }

    fn draw_world(&mut self, hud: &mut Hud) {
        let mut sprites = Vec::new();
        self.world.collect(Mat4::IDENTITY, &mut sprites);
        // Sorting layer, then order in layer, then back to front.
        sprites.sort_by(|a, b| (a.0.layer != 0).cmp(&(b.0.layer != 0)).then(a.0.order.cmp(&b.0.order))
            .then(b.1.w_axis.z.total_cmp(&a.1.w_axis.z)));
        let (w, h) = (screen_width(), screen_height());
        let f = h * 0.5 / (self.fov.to_radians() * 0.5).tan();
        let project = |p: Vec3| vec2(w * 0.5 + p.x / p.z * f, h * 0.5 - p.y / p.z * f);
        let actor = self.world.actor_matrix("MonkeyAce");
        let mut actor_drawn = false;
        for (s, m) in sprites {
            if !actor_drawn && actor.is_some_and(|a| s.layer != 0 || s.order > 0 || (s.order == 0 && m.w_axis.z <= a.w_axis.z)) {
                if let Some(a) = actor { Self::draw_plane(&mut self.plane, self.began, self.fov, a); }
                actor_drawn = true;
            }
            let size = s.size;
            let lo = -s.pivot * size;
            let corners = [vec2(lo.x, lo.y + size.y), vec2(lo.x + size.x, lo.y + size.y), vec2(lo.x, lo.y), vec2(lo.x + size.x, lo.y)]
                .map(|c| m.transform_point3(vec3(c.x, c.y, 0.0)));
            if corners.iter().any(|c| c.z <= 0.01) {
                continue;
            }
            let p = corners.map(project);
            // Our name in place of the BTD6 logo (DEVIATIONS.md), where it is and as it fades.
            if s.name == "BTD6Logo" {
                let (min, max) = (p.iter().fold(Vec2::MAX, |a, b| a.min(*b)), p.iter().fold(Vec2::MIN, |a, b| a.max(*b)));
                let r = Rect::new(min.x, min.y, max.x - min.x, max.y - min.y);
                draw_logo(r, s.color[3], &hud.fonts);
                draw_title_texts(r, r.w / s.size.x, s.color[3], &hud.fonts);
                continue;
            }
            if matches!(s.name.as_str(), "TitlePlus" | "TitleKidsPlus") {
                continue;
            }
            let Some(t) = hud.sprites.get(&s.name) else { continue };
            let tex = (*t.tex).clone();
            let color = Color::new(s.color[0], s.color[1], s.color[2], s.color[3]);
            draw_mesh(&Mesh {
                vertices: vec![
                    Vertex::new(p[0].x, p[0].y, 0.0, 0.0, 0.0, color),
                    Vertex::new(p[1].x, p[1].y, 0.0, 1.0, 0.0, color),
                    Vertex::new(p[2].x, p[2].y, 0.0, 0.0, 1.0, color),
                    Vertex::new(p[3].x, p[3].y, 0.0, 1.0, 1.0, color),
                ],
                indices: vec![0, 1, 2, 1, 3, 2],
                texture: Some(tex),
            });
        }
        if !actor_drawn
            && let Some(a) = actor { Self::draw_plane(&mut self.plane, self.began, self.fov, a); }
    }

    /// Draws the title; returns true once Start was clicked and the close animations finished.
    fn draw(&mut self, hud: &mut Hud) -> bool {
        let now = get_time();
        let dt = (now - self.last) as f32;
        self.last = now;
        let (ui_open, bg_open) = (self.ui.clip_length("TitleScreenUi", "TitleScreenUiOpen"), self.ui.clip_length("TitleScreenBg", "TitleScreenBgOpen"));
        let since = (now - self.began) as f32;
        if self.trace_frames { eprintln!("title-frame: {since:.6} {dt:.6}"); }
        let (ui_t, bg_t) = match self.skip {
            Some((at, u, b)) => (u + (now - at) as f32, b + (now - at) as f32),
            None => (since, since),
        };
        // Background: open, then idle.
        if animate_world(&mut self.world, &self.ui.runtime, "TitleScreenBgOpen", bg_t) {
            animate_world(&mut self.world, &self.ui.runtime, "TitleScreenBgIdle", 0.0);
        }
        if let Some(c) = self.closing {
            animate_world(&mut self.world, &self.ui.runtime, "TitleScreenBgClose", (now - c) as f32);
        }
        self.world.tick(dt, true);
        set_default_camera();
        if self.closing.is_none() { clear_background(BLACK); }
        self.draw_world(hud);
        match self.closing {
            Some(c) => { self.ui.play("TitleScreenUi", "TitleScreenUiClose", (now - c) as f32, false); }
            None => { self.ui.play("TitleScreenUi", "TitleScreenUiOpen", ui_t, false); }
        }
        hud.account_ui.poll();
        crate::frontend::account_preview::ensure(&self.root);
        let player=crate::frontend::account_preview::player_name();
        let info=format!("{TITLE_UI}/PlayerInfo");
        self.ui.node.set_active(&format!("{info}/LoginButton"),false);
        self.ui.node.set_active(&format!("{info}/PlayerNameTxt"),player.is_some());
        self.ui.node.set_text(&format!("{info}/PlayerNameTxt"),player.as_deref().unwrap_or(""));
        crate::uitree::block_input(hud.account_ui.is_open());
        self.ui.draw(hud);
        crate::uitree::block_input(false);
        if hud.account_ui.is_open() {
            hud.draw_account_ui();
            return false;
        }
        if let Some(c) = self.closing {
            if let Ok(folder) = std::env::var("RRBTD6_STARTUP_TRANSITION_OUT") {
                for (name, elapsed) in [("begin", 0.0), ("middle", 0.25), ("end", 0.49)] {
                    let path = std::path::PathBuf::from(&folder).join(format!("{name}.png"));
                    if now - c >= elapsed && !path.exists() { get_screen_data().export_png(path.to_str().unwrap()); }
                }
            }
            return now - c >= self.ui.clip_length("TitleScreenBg", "TitleScreenBgClose").max(0.25) as f64;
        }
        let opening = ui_t < ui_open || bg_t < bg_open;
        if let Ok(folder) = std::env::var("RRBTD6_STARTUP_SCREENS_OUT") {
            let path = std::path::PathBuf::from(folder).join("title.png");
            if !opening && since > ui_open.max(bg_open) + 1.0 && !path.exists() { get_screen_data().export_png(path.to_str().unwrap()); }
        }
        // The buttons work once they're in: TitleScreen.TransitionToMainMenu has no wait for the
        // background's open clip (the plane), which runs about a second longer than the UI's.
        let ui_opening = ui_t < ui_open;
        let test_start = std::env::var_os("RRBTD6_AUTOTEST").is_some() && std::env::var_os("RRBTD6_STARTUP_PRESS_START").is_some();
        let test_account=std::env::var_os("RRBTD6_AUTOTEST").is_some() && std::env::var_os("RRBTD6_STARTUP_ACCOUNT").is_some();
        if !ui_opening && (self.ui.node.clicked(&format!("{info}/PlayerNameTxt")) || test_account) {
            hud.account_ui.open(&self.root);
        } else if (self.ui.node.clicked(&format!("{TITLE_UI}/Start")) || test_start) && !ui_opening {
            // TitleScreen.TransitionToMainMenu (click sound, music fades over 2 s).
            self.closing = Some(now);
            if std::env::var_os("RRBTD6_PRESENTATION_CHECK").is_some() { crate::presentation_check::arm(); }
        } else if opening && self.ui.node.clicked(&format!("{TITLE_UI}/FullScreenButton")) && self.skip.is_none() {
            self.skip = Some((now, (SKIP_UI * ui_open).max(ui_t), (SKIP_BG * bg_open).max(bg_t)));
        }
        false
    }
}

// ---- The whole sequence -------------------------------------------------------------------------

enum Stage {
    /// Our splash (in place of NinjaKiwiSplashUI and its NZ On Air logo), from when it began.
    Splash(f64),
    Initial(Scene, f64, Option<f64>),
    Title(Box<Title>),
}

pub(crate) struct Startup {
    stage: Option<Stage>,
    root: std::path::PathBuf,
    version: String,
    player: Option<String>,
    progress: Option<(usize, &'static str)>,
    loaded: bool,
    /// "Skip Startup Screen": no splash, no loading screen, no opening animation: black while the data loads, then the
    /// title with Start already there.
    quick: bool,
    plane: Option<crate::anim::AnimModel>,
}

impl Startup {
    pub(crate) fn transitioning_home(&self) -> bool {
        matches!(&self.stage, Some(Stage::Title(title)) if title.closing.is_some())
    }
    pub(crate) fn new(root: &Path, version: String, player: Option<String>) -> Self {
        Self { stage: Some(Stage::Splash(get_time())), root: root.to_path_buf(), version, player, progress: None, loaded: false, quick: false, plane: None }
    }

    /// "Skip Startup Screen": straight to the title's finished state once the loading is done.
    pub(crate) fn skip_startup(&mut self) {
        self.quick = true;
        if matches!(self.stage, Some(Stage::Splash(..))) { self.next_initial(); }
    }

    fn next_initial(&mut self) {
        self.stage = Scene::load(&self.root, "InitialLoadingUI", Some("Canvas")).map(|mut s| {
            // InitialLoadingScreen.Start: no main/sub text yet, version and player id, no progress bar.
            let base = "Canvas/ScreenBoxer/InitialLoadingScreen";
            s.node.set_text(&format!("{base}/MainText"), "");
            s.node.set_text(&format!("{base}/SubText"), "");
            s.node.set_text(&format!("{base}/BuildInfo"), &self.version);
            s.node.set_text(&format!("{base}/PlayerId"), "");
            s.node.set_active(&format!("{base}/ProgressBar"), false);
            Stage::Initial(s, get_time(), None)
        });
        if self.stage.is_none() { self.next_title(); }
    }

    fn next_title(&mut self) {
        self.stage = Title::load(&self.root, &self.version, self.player.as_deref(), self.plane.take()).map(|t| Stage::Title(Box::new(t)));
    }

    pub(crate) fn set_plane(&mut self, plane: Option<crate::anim::AnimModel>) { self.plane = plane; }

    /// Poll real loading work between presentations so the original plane keeps animating.
    pub(crate) async fn task<F: std::future::Future>(&mut self, hud: &mut Hud, step: usize, label: &'static str, cap: u32, work: F) -> F::Output {
        let started = std::time::Instant::now();
        let interval = std::time::Duration::from_secs_f64(1.0 / if cap == 0 { 120 } else { cap.min(120) } as f64);
        self.progress = Some((step, label));
        // Play the splash before starting the jobs represented by the loading screen.
        while matches!(self.stage, Some(Stage::Splash(..))) {
            let began = std::time::Instant::now();
            self.draw(hud);
            let remaining = interval.saturating_sub(began.elapsed());
            if !remaining.is_zero() { std::thread::sleep(remaining); }
            next_frame().await;
        }
        let mut work = std::pin::pin!(work);
        loop {
            let began = std::time::Instant::now();
            self.draw(hud);
            if let Ok(folder) = std::env::var("RRBTD6_STARTUP_PROGRESS_OUT") {
                let path = std::path::PathBuf::from(folder).join(format!("step-{step}.png"));
                if !path.exists() { get_screen_data().export_png(path.to_str().unwrap()); }
            }
            next_frame().await;
            if let std::task::Poll::Ready(value) = work.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
                if std::env::var_os("RRBTD6_TIMING").is_some() {
                    eprintln!("startup: step {step}/8 completed ({label}) in {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
                }
                if step == 8 { self.loaded = true; }
                return value;
            }
            let remaining = interval.saturating_sub(began.elapsed());
            if !remaining.is_zero() { std::thread::sleep(remaining); }
        }
    }

    /// The title music should play (at this volume factor), or None.
    pub(crate) fn title_music(&self) -> Option<f32> {
        match &self.stage {
            Some(Stage::Title(t)) => Some(t.closing.map(|c| (1.0 - (get_time() - c) / MUSIC_FADE).clamp(0.0, 1.0) as f32).unwrap_or(1.0)),
            _ => None,
        }
    }

    /// Draws the current screen; true once the player pressed Start and the title closed.
    pub(crate) fn draw(&mut self, hud: &mut Hud) -> bool {
        crate::platform::tint_title_bar();
        // The window was created hidden: it comes up with the first screen worth seeing (the splash, or with Skip Startup
        // Screen the title), and at the latest after 20 s.
        if !self.quick || matches!(self.stage, Some(Stage::Title(_))) || get_time() > 20.0 { crate::platform::show_window(); }
        let now = get_time();
        set_default_camera();
        match &mut self.stage {
            None => return true,
            Some(Stage::Splash(began)) => {
                clear_background(BLACK);
                let t = now - *began;
                let alpha = (t / SPLASH_FADE).min((SPLASH_TIME - t) / SPLASH_FADE).clamp(0.0, 1.0) as f32;
                let (w, h) = (screen_width(), screen_height());
                draw_rectangle(0.0, 0.0, w, h, Color { a: alpha, ..BRAND_BLUE });
                draw_splash_banner(w, h, alpha);
                if let Ok(folder) = std::env::var("RRBTD6_STARTUP_SCREENS_OUT") {
                    let path = std::path::PathBuf::from(folder).join("splash.png");
                    if t >= SPLASH_TIME * 0.5 && !path.exists() { get_screen_data().export_png(path.to_str().unwrap()); }
                }
                if t >= SPLASH_TIME { self.next_initial(); }
            }
            Some(Stage::Initial(..)) if self.quick => {
                clear_background(BLACK);
                if self.loaded {
                    self.next_title();
                    // The opening is over (the plane, the logo, the buttons): Start is there at once.
                    if let Some(Stage::Title(t)) = &mut self.stage { t.began = get_time() - 1000.0; }
                }
            }
            Some(Stage::Initial(s, began, closing)) => {
                clear_background(BLACK);
                let t = (now - *began) as f32;
                let open = s.clip_length("InitialLoadingScene", "InitialLoadingOpen");
                match *closing {
                    Some(c) => { s.play("InitialLoadingScene", "InitialLoadingClose", (now - c) as f32, false); }
                    None => if s.play("InitialLoadingScene", "InitialLoadingOpen", t, false) {
                        s.play("InitialLoadingScene", "InitialLoadingIdle", t - open, true);
                    },
                }
                s.play("LoadingCloudPuff", "LoadingCloudPuff", t, true);
                s.play("LoadingPlaneSprites", "LoadingPlaneSprites", t, true);
                s.play("LoadingPlaneSprites", "LoadingPlaneBob", t, true);
                if let Some((step, label)) = self.progress {
                    let base = "Canvas/ScreenBoxer/InitialLoadingScreen";
                    s.node.set_text(&format!("{base}/MainText"), label);
                    s.node.set_text(&format!("{base}/SubText"), &format!("Step {step} of 8..."));
                }
                s.draw(hud);
                if closing.is_none() && self.loaded && t >= open { *closing = Some(now); }
                let close = s.clip_length("InitialLoadingScene", "InitialLoadingClose");
                if closing.is_some_and(|c| now - c >= close as f64) { self.next_title(); }
            }
            Some(Stage::Title(t)) => if t.draw(hud) { self.stage = None; return true; },
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close(a: f32, b: f32) -> bool { (a - b).abs() < 1e-4 }
    fn close3(a: Vec3, b: Vec3) -> bool { (a - b).length() < 1e-4 }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rrbtd6-startup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ui/prefabs")).unwrap();
        dir
    }

    fn sprite(name: &str) -> Value {
        json!({"type": "SpriteRenderer", "sprite": name, "ppu": 100.0, "rect": [200.0, 50.0], "color": [1.0, 0.5, 0.25, 0.75],
            "layer": 3, "order": -2, "pivot": [0.0, 1.0]})
    }

    #[test]
    fn title_sprites_lists_the_world_and_title_images_once_each_and_nothing_else() {
        let dir = scratch("sprites");
        let prefab = json!({"children": [
            {"name": "TitleScreenBg", "comps": [sprite("Sky")], "children": [
                {"name": "Island", "comps": [sprite("Island"), {"type": "Image", "sprite": "NotAWorldImage"}], "children": [
                    {"name": "Tree", "comps": [sprite("Sky")]}]}]},
            {"name": "Canvas", "children": [{"name": "ScreenBoxer", "children": [
                {"name": "TitleScreen", "comps": [{"type": "Image", "sprite": "StartButton"}], "children": [
                    {"name": "Logo", "comps": [{"type": "Image", "sprite": "Logo"}, {"type": "Image"}]}]},
                {"name": "OtherPage", "comps": [{"type": "Image", "sprite": "Lazy"}]}]}]},
            {"name": "Camera", "comps": [sprite("CameraSprite")]}]});
        std::fs::write(dir.join("ui/prefabs/TitleScreenUI.json"), prefab.to_string()).unwrap();
        assert_eq!(title_sprites(&dir), ["Island", "Logo", "Sky", "StartButton"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn title_sprites_is_empty_without_a_readable_prefab() {
        let dir = scratch("missing");
        assert!(title_sprites(&dir).is_empty());
        for bad in ["", "not json", "[1, 2]", "{\"children\": 5}", "{\"children\": [7, {\"name\": 3, \"comps\": {}}]}"] {
            std::fs::write(dir.join("ui/prefabs/TitleScreenUI.json"), bad).unwrap();
            assert!(title_sprites(&dir).is_empty(), "{bad}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_world_node_reads_its_transform_sprite_and_mover() {
        let w = World::from_json(&json!({"name": "Balloon", "transform": {"pos": [1.0, 2.0, 3.0], "rot": [0.0, 0.0, 0.0, 1.0], "scale": [2.0, 2.0, 2.0]},
            "comps": [sprite("Balloon"), {"type": "CustomMoveAnimator", "duration": 2.0, "speedMultiplier": 0.5, "loop": 1,
                "isPlaying": 1, "startOffset": [0.0, 0.0, 0.0], "endOffset": [0.0, 4.0, 0.0], "curve": {"keys": [[0, 0, 1, 1], [1, 1, 1, 1]]}}],
            "children": [{"name": "Rope"}, {"name": "Hidden", "active": false}]}));
        assert_eq!(w.name, "Balloon");
        assert!(w.active);
        assert!(close3(w.pos, vec3(1.0, 2.0, 3.0)) && close3(w.scale, Vec3::splat(2.0)));
        let s = w.sprite.as_ref().unwrap();
        assert_eq!((s.name.as_str(), s.layer, s.order), ("Balloon", 3, -2));
        assert_eq!(s.color, [1.0, 0.5, 0.25, 0.75]);
        assert!(close(s.size.x, 2.0) && close(s.size.y, 0.5) && s.pivot == vec2(0.0, 1.0));
        let m = w.mover.as_ref().unwrap();
        assert!(m.looped && m.playing && close(m.duration, 2.0) && close(m.speed, 0.5) && m.keys.len() == 2);
        assert_eq!(w.children.iter().map(|c| (c.name.as_str(), c.active)).collect::<Vec<_>>(), [("Rope", true), ("Hidden", false)]);
    }

    #[test]
    fn missing_or_odd_world_fields_fall_back_instead_of_failing() {
        let w = World::from_json(&json!({"transform": {"rot": [1.0, 2.0], "scale": "big"},
            "comps": [{"type": "SpriteRenderer", "sprite": "NoPpu", "rect": [1, 1]},
                {"type": "SpriteRenderer", "enabled": false, "sprite": "Off", "ppu": 1, "rect": [1, 1]},
                {"type": "CustomMoveAnimator", "duration": 0.0}],
            "children": "none"}));
        assert_eq!(w.name, "");
        assert!(w.active && w.pos == Vec3::ZERO && w.scale == Vec3::ONE && w.rot == Quat::IDENTITY);
        assert!(w.sprite.is_none(), "a sprite needs ppu and a rect, and a disabled one is ignored");
        let m = w.mover.unwrap();
        assert!(m.duration > 0.0 && close(m.speed, 1.0));
        // Only an explicit 0 turns loop / isPlaying off (as main reads them today).
        assert!(m.looped && m.playing);
        assert!(w.children.is_empty());
        for odd in [json!(null), json!(5), json!("x"), json!([1, 2])] {
            let w = World::from_json(&odd);
            assert!(w.sprite.is_none() && w.mover.is_none() && w.children.is_empty());
        }
    }

    fn tree() -> World {
        World::from_json(&json!({"name": "Root", "transform": {"pos": [10.0, 0.0, 0.0]}, "children": [
            {"name": "A", "transform": {"pos": [0.0, 1.0, 0.0], "scale": [2.0, 2.0, 2.0]}, "comps": [sprite("A")], "children": [
                {"name": "B", "transform": {"pos": [0.0, 0.0, 1.0]}, "comps": [sprite("B")]},
                {"name": "Off", "active": false, "comps": [sprite("Off")], "children": [{"name": "Under", "comps": [sprite("Under")]}]}]}]}))
    }

    #[test]
    fn find_mut_follows_names_and_the_empty_path_is_the_root() {
        let mut w = tree();
        assert_eq!(w.find_mut("").unwrap().name, "Root");
        assert_eq!(w.find_mut("/A//B").unwrap().name, "B");
        assert!(w.find_mut("A/Nope").is_none() && w.find_mut("B").is_none());
        w.find_mut("A/B").unwrap().pos = vec3(5.0, 5.0, 5.0);
        assert!(close3(w.children[0].children[0].pos, Vec3::splat(5.0)));
    }

    #[test]
    fn actor_matrix_composes_parents_and_stops_at_inactive_nodes() {
        let w = tree();
        let m = w.actor_matrix("A/B").unwrap();
        // Root moves 10 on x, A moves 1 on y and doubles, B moves 1 on z in A's (doubled) space.
        assert!(close3(m.transform_point3(Vec3::ZERO), vec3(10.0, 1.0, 2.0)));
        assert!(w.actor_matrix("A/Off").is_none() && w.actor_matrix("A/Off/Under").is_none() && w.actor_matrix("A/X").is_none());
        let mut hidden = tree();
        hidden.active = false;
        assert!(hidden.actor_matrix("A").is_none());
    }

    #[test]
    fn collect_skips_inactive_branches_and_carries_the_parent_transform() {
        let w = tree();
        let mut out = Vec::new();
        w.collect(Mat4::IDENTITY, &mut out);
        let names: Vec<_> = out.iter().map(|(s, _)| s.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
        assert!(close3(out[1].1.transform_point3(Vec3::ZERO), vec3(10.0, 1.0, 2.0)));
    }

    #[test]
    fn hermite_matches_its_keys_clamps_outside_and_is_smooth_between() {
        assert_eq!(hermite(&[], 0.5), 0.0);
        let keys = [[0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0]];
        assert_eq!(hermite(&keys, -1.0), 0.0);
        assert_eq!(hermite(&keys, 2.0), 1.0);
        assert!(close(hermite(&keys, 0.5), 0.5), "flat tangents: smoothstep, halfway at the middle");
        assert!(hermite(&keys, 0.25) < 0.25 && hermite(&keys, 0.75) > 0.75);
        let linear = [[0.0, 0.0, 2.0, 2.0], [2.0, 4.0, 2.0, 2.0]];
        for t in [0.0, 0.3, 1.0, 1.7, 2.0] { assert!(close(hermite(&linear, t), 2.0 * t), "{t}"); }
        let three = [[0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [2.0, 0.0, 0.0, 0.0]];
        assert!(close(hermite(&three, 1.0), 1.0) && close(hermite(&three, 1.5), 0.5));
        assert_eq!(hermite(&[[0.5, 7.0, 0.0, 0.0]], 0.9), 7.0);
        // Two keys at the same time don't divide by zero.
        assert!(hermite(&[[1.0, 0.0, 0.0, 0.0], [1.0, 1.0, 0.0, 0.0], [2.0, 2.0, 0.0, 0.0]], 1.5).is_finite());
    }

    #[test]
    fn euler_turns_unity_degrees_into_the_same_rotation() {
        assert!(euler(Vec3::ZERO).abs_diff_eq(Quat::IDENTITY, 1e-6));
        assert!(close3(euler(vec3(0.0, 90.0, 0.0)) * Vec3::X, vec3(0.0, 0.0, -1.0)));
        assert!(close3(euler(vec3(0.0, 0.0, 90.0)) * Vec3::X, Vec3::Y));
        // Unity applies Z, then X, then Y.
        let v = vec3(1.0, 2.0, 3.0);
        let expected = Quat::from_rotation_y(30f32.to_radians()) * (Quat::from_rotation_x(20f32.to_radians()) * (Quat::from_rotation_z(10f32.to_radians()) * v));
        assert!(close3(euler(vec3(20.0, 30.0, 10.0)) * v, expected));
    }

    fn mover(looped: bool, playing: bool) -> World {
        World::from_json(&json!({"name": "Root", "children": [{"name": "M", "transform": {"pos": [1.0, 0.0, 0.0]},
            "comps": [{"type": "CustomMoveAnimator", "duration": 2.0, "speedMultiplier": 1.0, "loop": looped as i32, "isPlaying": playing as i32,
                "startOffset": [0.0, 0.0, 0.0], "endOffset": [0.0, 10.0, 0.0], "curve": {"keys": [[0, 0, 1, 1], [1, 1, 1, 1]]}}]}]}))
    }

    #[test]
    fn a_mover_eases_from_home_and_holds_its_end() {
        let mut w = mover(false, true);
        w.tick(1.0, true);
        assert!(close3(w.children[0].pos, vec3(1.0, 5.0, 0.0)), "halfway after 1 of 2 seconds");
        w.tick(5.0, true);
        assert!(close3(w.children[0].pos, vec3(1.0, 10.0, 0.0)));
        w.tick(5.0, true);
        assert!(close3(w.children[0].pos, vec3(1.0, 10.0, 0.0)), "stays at the end, not offset again");
    }

    #[test]
    fn a_looping_mover_wraps_and_a_hidden_one_starts_over() {
        let mut w = mover(true, true);
        w.tick(2.5, true);
        assert!(close3(w.children[0].pos, vec3(1.0, 2.5, 0.0)));
        w.tick(1.0, false);
        assert_eq!(w.children[0].mover.as_ref().unwrap().elapsed, 0.0);
        w.active = false;
        w.tick(1.0, true);
        assert_eq!(w.children[0].mover.as_ref().unwrap().elapsed, 0.0, "a hidden parent hides it too");
        w.active = true;
        w.tick(1.0, true);
        assert!(close3(w.children[0].pos, vec3(1.0, 5.0, 0.0)), "home is kept across the reset");
        let mut stopped = mover(true, false);
        stopped.tick(1.0, true);
        assert!(close3(stopped.children[0].pos, vec3(1.0, 0.0, 0.0)));
    }

    fn clip(bindings: Value) -> Value {
        json!({"animators": [{"controller": "Other", "clips": [{"name": "Open", "stop": 9.0, "bindings": []}]},
            {"controller": "TitleScreenBg", "clips": [{"name": "Open", "stop": 2.0, "bindings": bindings}]}]})
    }

    #[test]
    fn animate_world_applies_each_kind_of_binding_and_reports_the_end() {
        let mut w = tree();
        let data = clip(json!([
            {"path": "TitleScreenBgA", "type": 4, "attribute": 1, "curves": [[[0.0, 0.0, 0.0, 1.0, 0.0]], null, null], "end": [0.0, 7.0]},
            {"path": "A/B", "type": 4, "attribute": 3, "curves": [], "end": [3.0, 3.0, 3.0]},
            {"path": "A", "type": 4, "attribute": 4, "end": [0.0, 0.0, 90.0]},
            {"path": "A/Off", "type": 1, "property": "m_IsActive", "end": [1.0]},
            {"path": "A/B", "type": 2, "property": "m_Color.a", "end": [0.25]},
            {"path": "A/Missing", "type": 4, "attribute": 1, "end": [9.0, 9.0, 9.0]},
            {"type": 4, "attribute": 1, "end": [9.0, 9.0, 9.0]}]));
        assert!(!animate_world(&mut w, &data, "Open", 1.5));
        let a = &w.children[0];
        assert!(close3(a.pos, vec3(1.5, 7.0, 0.0)), "curve for x, end value for y, old z kept: {}", a.pos);
        assert!(close3(a.rot * Vec3::X, Vec3::Y));
        assert!(close3(a.children[0].scale, Vec3::splat(3.0)));
        assert!(a.children[1].active);
        assert_eq!(a.children[0].sprite.as_ref().unwrap().color[3], 0.25);
        assert!(animate_world(&mut w, &data, "Open", 5.0));
        assert!(close3(w.children[0].pos, vec3(2.0, 7.0, 0.0)), "time stops at the clip's end");
    }

    #[test]
    fn animate_world_ignores_unknown_clips_and_bad_data() {
        let mut w = tree();
        let before = w.children[0].pos;
        assert!(animate_world(&mut w, &clip(json!([])), "Nope", 1.0));
        for data in [json!(null), json!(3), json!({"animators": "x"}), clip(json!("bindings")), clip(json!([1, "x", {"path": 5}]))] {
            animate_world(&mut w, &data, "Open", 1.0);
        }
        assert_eq!(w.children[0].pos, before);
    }
}

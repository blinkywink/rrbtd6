//! Game UI primitives: TextMeshPro SDF fonts (tools/assets/export_font.py) rendered with the
//! TMP_SDF shader maths and the game's material settings, and a sprite library over the
//! exported atlases (tools/assets/export_sprites.py) with 9-slice borders.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation, PipelineParams};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SDF_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec4 color;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    color = color0 / 255.0;
    uv = texcoord;
}
"#;

// TMP_SDF.shader fragment: GetColor() face/outline blend plus the underlay pass. Output is
// premultiplied alpha. P0 = (scale, bias, outline, softness); U = (uv offset, bScale, bBias).
const SDF_FS: &str = r#"#version 100
precision highp float;
varying lowp vec4 color;
varying highp vec2 uv;
uniform sampler2D Texture;
uniform vec4 P0;
uniform vec4 FaceColor;
uniform vec4 OutlineColor;
uniform vec4 UnderlayColor;
uniform vec4 U;
void main() {
    float c = texture2D(Texture, uv).a;
    float sd = (P0.y - c) * P0.x;
    float outline = P0.z;
    float softness = P0.w;
    vec4 face = FaceColor * color;
    vec4 oc = OutlineColor;
    oc.a *= color.a;
    float faceAlpha = 1.0 - clamp((sd - outline * 0.5 + softness * 0.5) / (1.0 + softness), 0.0, 1.0);
    float outlineAlpha = clamp(sd + outline * 0.5, 0.0, 1.0) * sqrt(min(1.0, outline));
    face.rgb *= face.a;
    oc.rgb *= oc.a;
    face = mix(face, oc, outlineAlpha);
    face *= faceAlpha;
    if (UnderlayColor.a > 0.0) {
        float d = texture2D(Texture, uv + U.xy).a * U.z;
        vec4 ul = UnderlayColor;
        ul.rgb *= ul.a;
        ul *= color.a;
        face += ul * clamp(d - U.w, 0.0, 1.0) * (1.0 - face.a);
    }
    gl_FragColor = face;
}
"#;

/// TMP material properties (dumped per text by dump_ui_prefab.py).
#[derive(Clone, Debug)]
pub struct TmpStyle {
    pub face: Color,
    pub outline: Color,
    pub outline_width: f32,
    pub outline_softness: f32,
    pub face_dilate: f32,
    pub underlay: Option<(Color, Vec2, f32, f32)>,
    pub gradient_scale: f32,
    pub ratio_a: f32,
    pub ratio_c: f32,
    pub weight_normal: f32,
    pub weight_bold: f32,
}

impl Default for TmpStyle {
    fn default() -> Self {
        Self {
            face: WHITE,
            outline: BLACK,
            outline_width: 0.0,
            outline_softness: 0.0,
            face_dilate: 0.0,
            underlay: None,
            gradient_scale: 6.0,
            ratio_a: 1.0,
            ratio_c: 1.0,
            weight_normal: 0.0,
            weight_bold: 0.75,
        }
    }
}

pub fn color(v: &serde_json::Value) -> Option<Color> {
    let a = v.as_array()?;
    let f = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32;
    Some(Color::new(f(0), f(1), f(2), f(3)))
}

impl TmpStyle {
    pub fn from_json(m: &serde_json::Value) -> Self {
        let mut s = Self::default();
        let f = |k: &str, d: f32| m[k].as_f64().map(|x| x as f32).unwrap_or(d);
        let keywords: Vec<&str> = m["keywords"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        s.face = color(&m["_FaceColor"]).unwrap_or(WHITE);
        s.outline = color(&m["_OutlineColor"]).unwrap_or(BLACK);
        s.outline_width = f("_OutlineWidth", 0.0);
        s.outline_softness = f("_OutlineSoftness", 0.0);
        s.face_dilate = f("_FaceDilate", 0.0);
        s.gradient_scale = f("_GradientScale", 6.0);
        s.ratio_a = f("_ScaleRatioA", 1.0);
        s.ratio_c = f("_ScaleRatioC", 1.0);
        s.weight_normal = f("_WeightNormal", 0.0);
        s.weight_bold = f("_WeightBold", 0.75);
        if keywords.contains(&"UNDERLAY_ON") {
            s.underlay = Some((
                color(&m["_UnderlayColor"]).unwrap_or(BLACK),
                vec2(f("_UnderlayOffsetX", 0.0), f("_UnderlayOffsetY", 0.0)),
                f("_UnderlayDilate", 0.0),
                f("_UnderlaySoftness", 0.0),
            ));
        }
        s
    }
}

#[derive(Clone)]
struct Glyph {
    src: Rect,
    /// In the font's own units (a fallback font's glyph scaled to them).
    bearing: Vec2,
    advance: f32,
    /// Atlas: 0 the font's own, k its k-th fallback's (SdfFont::extra).
    tex: usize,
    /// The glyph's font point size over this font's: 1 for its own glyphs.
    scale: f32,
    /// Its atlas' padding.
    pad: f32,
}

/// A TMP font asset's font.json and its fallback chain (m_FallbackFontAssetTable, depth first, each
/// font once): `dir`'s, then the fallbacks' (fonts/lang/<name>, export_languages.py).
pub fn font_chain(dir: &Path) -> Vec<(PathBuf, serde_json::Value)> {
    fn walk(dir: &Path, lang_root: Option<&Path>, out: &mut Vec<(PathBuf, serde_json::Value)>) {
        if out.iter().any(|(d, _)| d == dir) {
            return;
        }
        let Some(meta) = std::fs::read_to_string(dir.join("font.json")).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) else { return };
        let fallbacks: Vec<String> = meta["fallbacks"].as_array().map(|a| a.iter().filter_map(|f| f.as_str().map(str::to_string)).collect()).unwrap_or_default();
        out.push((dir.to_owned(), meta));
        if let Some(root) = lang_root {
            for f in fallbacks {
                walk(&root.join(f), Some(root), out);
            }
        }
    }
    let lang_root = dir.ancestors().find(|a| a.file_name().is_some_and(|n| n == "lang")).map(Path::to_path_buf);
    let mut out = Vec::new();
    walk(dir, lang_root.as_deref(), &mut out);
    out
}

/// Every glyph the chain draws: TMP's lookup, the font's own first, then each fallback's, scaled
/// by the point sizes (TMP_Text: a fallback glyph's scale is fontSize / its font's point size).
/// Arabic presentation forms a font lacks draw its letter (lang::shape_rtl emits every form).
fn chain_glyphs(chain: &[(PathBuf, serde_json::Value)]) -> HashMap<char, Glyph> {
    let mut glyphs = HashMap::new();
    let point = chain.first().and_then(|(_, m)| m["point_size"].as_f64()).unwrap_or(1.0) as f32;
    for (k, (_, meta)) in chain.iter().enumerate() {
        let scale = point / (meta["point_size"].as_f64().unwrap_or(point as f64) as f32).max(1e-3);
        let pad = meta["padding"].as_f64().unwrap_or(0.0) as f32;
        let Some(table) = meta["glyphs"].as_object() else { continue };
        for (key, g) in table {
            let Some(c) = key.parse::<u32>().ok().and_then(char::from_u32) else { continue };
            let f = |i: usize| g[i].as_f64().unwrap_or(0.0) as f32;
            glyphs.entry(c).or_insert(Glyph { src: Rect::new(f(0), f(1), f(2), f(3)), bearing: vec2(f(4), f(5)) * scale, advance: f(6) * scale, tex: k, scale, pad });
        }
    }
    for (form, letter) in crate::lang::presentation_bases() {
        if !glyphs.contains_key(&form)
            && let Some(g) = glyphs.get(&letter).cloned() {
                glyphs.insert(form, g);
            }
    }
    glyphs
}

pub struct SdfFont {
    identity:u64,
    tex: Texture2D,
    /// The fallback fonts' atlases (Glyph::tex 1..).
    extra: Vec<Texture2D>,
    glyphs: HashMap<char, Glyph>,
    pub point: f32,
    pub ascent: f32,
    pub descent: f32,
    pub line_height: f32,
    padding: f32,
    atlas: Vec2,
}

impl SdfFont {
    pub async fn load(dir: &Path) -> Option<Self> {
        let dir=dir.to_owned();let (chain,images)=crate::load_work::spawn(move||{
            let chain=font_chain(&dir);
            let images=chain.iter().map(|(d,_)|std::fs::read(d.join("atlas.png")).ok().and_then(|b|Image::from_file_with_format(&b,Some(ImageFormat::Png)).ok())).collect::<Vec<_>>();
            (!chain.is_empty()&&images[0].is_some()).then_some((chain,images))
        }).await?;
        let mut texs = Vec::new();
        for image in &images {
            let tex = match image { Some(i) => crate::render3d::upload_cooperative(i, false).await, None => Texture2D::empty() };
            tex.set_filter(FilterMode::Linear);
            texs.push(tex);
        }
        let glyphs = chain_glyphs(&chain);
        let meta = &chain[0].1;
        let tex = texs.remove(0);
        let f = |k: &str| meta[k].as_f64().unwrap_or(0.0) as f32;
        Some(Self {
            identity:{static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)},
            tex,
            extra: texs,
            glyphs,
            point: f("point_size"),
            ascent: f("ascent"),
            descent: f("descent"),
            line_height: f("line_height"),
            padding: f("padding"),
            atlas: vec2(meta["atlas"][0].as_f64()? as f32, meta["atlas"][1].as_f64()? as f32),
        })
    }

    /// Width of one line in font units (multiply by size / point).
    pub fn line_width(&self, text: &str, spacing: f32) -> f32 {
        text.chars().map(|c| if c == WORDMARK_CHAR { self.wordmark_size().x + spacing } else { self.glyphs.get(&c).map_or(0.0, |g| g.advance + spacing) }).sum()
    }

    /// The inline wordmark's size in font units: as tall as the capital letters (plus the lettering's outline).
    fn wordmark_size(&self) -> Vec2 {
        let cap = self.glyphs.get(&'H').map_or(self.point * 0.7, |g| g.bearing.y);
        let h = cap * 1.18;
        vec2(h * WORDMARK_ASPECT, h)
    }
}

/// A title string holding this character shows the RustTD6 wordmark (assets/brand) in its place, as
/// tall as the font's capitals: "Welcome to <U+E000>!" (write it as a {E000} escape). Text elsewhere never contains it.
const WORDMARK_CHAR: char = '\u{E000}';
/// width / height of assets/brand/rusttd6-wordmark-640.png (640 x 115).
const WORDMARK_ASPECT: f32 = 640.0 / 115.0;
const ADVANCED_ICON_PNG: &[u8] = include_bytes!("../../assets/brand/advanced-icon.png");
/// The empty Custom slots of the profile pickers (tools/assets/make_custom_slot.py).
const CUSTOM_SLOTS: [(&str, &[u8]); 2] = [
    ("CustomAvatarSlot", include_bytes!("../../assets/brand/custom-avatar-slot.png")),
    ("CustomBannerSlot", include_bytes!("../../assets/brand/custom-banner-slot.png")),
];
const WORDMARK_PNG: &[u8] = include_bytes!("../../assets/brand/rusttd6-wordmark-640.png");

pub struct Fonts {
    pub fonts: HashMap<String, SdfFont>,
    mat: Material,
    wordmark: Texture2D,
}

/// Text layout request in screen pixels (y down).
pub struct TextBox<'a> {
    pub text: &'a str,
    pub rect: Rect,
    pub size: f32,
    pub color: Color,
    pub h_align: i64,
    pub v_align: i64,
    pub style: &'a TmpStyle,
    pub bold: bool,
    pub spacing: f32,
    /// TMP vertex gradient corners (TL, TR, BL, BR), each multiplied by `color` per glyph quad.
    pub gradient: Option<[Color; 4]>,
}

impl Fonts {
    pub async fn load(root: &Path, names: &[(&str, &str)]) -> Self {
        let mut fonts = HashMap::new();
        for (name, dir) in names {
            if let Some(f) = SdfFont::load(&crate::lang::font_dir(root, dir)).await {
                fonts.insert(name.to_string(), f);
            }
        }
        let mat = load_material(
            ShaderSource::Glsl { vertex: SDF_VS, fragment: SDF_FS },
            MaterialParams {
                pipeline_params: PipelineParams {
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("P0", UniformType::Float4),
                    UniformDesc::new("FaceColor", UniformType::Float4),
                    UniformDesc::new("OutlineColor", UniformType::Float4),
                    UniformDesc::new("UnderlayColor", UniformType::Float4),
                    UniformDesc::new("U", UniformType::Float4),
                ],
                ..Default::default()
            },
        )
        .expect("tmp sdf shader");
        let wordmark = Texture2D::from_image(&Image::from_file_with_format(WORDMARK_PNG, Some(ImageFormat::Png)).expect("wordmark png"));
        wordmark.set_filter(FilterMode::Linear);
        Self { fonts, mat, wordmark }
    }

    pub fn get(&self, name: &str) -> Option<&SdfFont> {
        // Unresolved external references must not choose a random face each launch.
        self.fonts.get(name)
            .or_else(||self.fonts.get("Btd6FontTitleSDF"))
            .or_else(||self.fonts.get("Btd6FontBodySDF"))
            .or_else(||self.fonts.iter().min_by_key(|(name,_)|*name).map(|(_,font)|font))
    }

    pub(crate) fn layout_identity(&self,name:&str)->(u64,[u32;4]){
        self.get(name).map_or((0,[0;4]),|f|(f.identity,[f.point.to_bits(),f.ascent.to_bits(),f.descent.to_bits(),f.line_height.to_bits()]))
    }

    /// Lines laid out like TMP (no word wrap): returns the size actually used.
    pub fn line_size(&self, font: &str, text: &str, size: f32, spacing: f32) -> Vec2 {
        let Some(f) = self.get(font) else { return Vec2::ZERO };
        let text = &*crate::lang::display(text);
        let k = size / f.point;
        let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
        let w = lines.iter().map(|l| f.line_width(l, spacing)).fold(0.0, f32::max) * k;
        vec2(w, (f.ascent - f.descent + (lines.len() as f32 - 1.0) * f.line_height) * k)
    }

    /// Greedy word wrap of each line to `width` (same units as `size`).
    pub fn wrap(&self, font: &str, text: &str, size: f32, spacing: f32, width: f32) -> String {
        let text = &*crate::lang::display(text);
        let mut out = String::new();
        for (i, para) in text.trim_end_matches('\n').split('\n').enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let mut line = String::new();
            for word in para.split(' ') {
                let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && self.line_size(font, &cand, size, spacing).x > width {
                    out.push_str(&line);
                    out.push('\n');
                    line = word.to_string();
                } else {
                    line = cand;
                }
            }
            out.push_str(&line);
        }
        out
    }

    pub fn draw(&self, font: &str, b: &TextBox) {
        let Some(f) = self.get(font) else { return };
        // Text drawn straight (HUD, popups): in the active language when it is a game text
        // (lang::display; uitree's text already is).
        let shown = crate::lang::display(b.text);
        let b = &TextBox { text: &shown, ..*b };
        let k = b.size / f.point;
        let dpi = screen_dpi_scale();
        let s = b.style;
        // TMP_SDF vertex: scale = screen px per SDF unit; bias/weight from dilate and bold.
        // The material's gradient scale (padding + 1) is for the Latin atlases (padding 5); another
        // language's font keeps its own spread (its folder's same-named material, padding 7-8 for CJK titles / Arabic).
        let gradient_scale = s.gradient_scale * (f.padding + 1.0) / 6.0;
        let scale = k * dpi * gradient_scale;
        let weight = ((if b.bold { s.weight_bold } else { s.weight_normal }) / 4.0 + s.face_dilate) * s.ratio_a * 0.5;
        let bias = (0.5 - weight) + 0.5 / scale;
        let outline = s.outline_width * s.ratio_a * scale;
        let softness = s.outline_softness * s.ratio_a * scale;
        let (ucol, uoff) = match s.underlay {
            Some((c, off, dilate, soft)) => {
                let bscale = scale / (1.0 + soft * s.ratio_c * scale);
                let bbias = (0.5 - weight) * bscale - 0.5 - dilate * s.ratio_c * 0.5 * bscale;
                // Unity UVs are v-up; the exported atlas is v-down.
                let du = -(off.x * s.ratio_c) * gradient_scale / f.atlas.x;
                let dv = (off.y * s.ratio_c) * gradient_scale / f.atlas.y;
                (c, vec4(du, dv, bscale, bbias))
            }
            None => (Color::new(0.0, 0.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0)),
        };
        self.mat.set_uniform("P0", vec4(scale, bias, outline, softness));
        self.mat.set_uniform("FaceColor", vec4(s.face.r, s.face.g, s.face.b, s.face.a));
        self.mat.set_uniform("OutlineColor", vec4(s.outline.r, s.outline.g, s.outline.b, s.outline.a));
        self.mat.set_uniform("UnderlayColor", vec4(ucol.r, ucol.g, ucol.b, ucol.a));
        self.mat.set_uniform("U", uoff);
        gl_use_material(&self.mat);
        let lines: Vec<&str> = b.text.trim_end_matches('\n').split('\n').collect();
        let block_h = (f.ascent - f.descent + (lines.len() as f32 - 1.0) * f.line_height) * k;
        // TMP vertical alignment: Top 256, Middle 512, Bottom 1024, Geometry 4096 (the glyphs'
        // own extent centred; one line); others treated as Middle.
        let top = match b.v_align {
            256 => b.rect.y,
            1024 => b.rect.bottom() - block_h,
            4096 if lines.len() == 1 => {
                let gs = lines[0].chars().filter_map(|c| f.glyphs.get(&c)).filter(|g| g.src.h > 1.0);
                let (hi, lo) = gs.fold((f32::MIN, f32::MAX), |(hi, lo), g| (hi.max(g.bearing.y), lo.min(g.bearing.y - g.src.h)));
                if hi > lo {
                    // The glyph box [lo, hi] above the baseline, centred in the rect: baseline at
                    // the centre + its middle (screen y down); `top` is the baseline less ascent.
                    b.rect.y + b.rect.h / 2.0 + (hi + lo) / 2.0 * k - f.ascent * k
                } else {
                    b.rect.y + (b.rect.h - block_h) / 2.0
                }
            }
            _ => b.rect.y + (b.rect.h - block_h) / 2.0,
        };
        let p = f.padding;
        for (i, line) in lines.iter().enumerate() {
            let w = f.line_width(line, b.spacing) * k;
            let mut pen = match b.h_align {
                1 | 8 | 16 => b.rect.x,
                4 => b.rect.right() - w,
                _ => b.rect.x + (b.rect.w - w) / 2.0,
            };
            let baseline = top + (f.ascent + i as f32 * f.line_height) * k;
            for c in line.chars() {
                if c == WORDMARK_CHAR {
                    // The wordmark inline: capital height, centred on the capitals, in its own colours.
                    let size = f.wordmark_size() * k;
                    let cap = f.glyphs.get(&'H').map_or(f.point * 0.7, |g| g.bearing.y) * k;
                    gl_use_default_material();
                    draw_texture_ex(&self.wordmark, pen, baseline - cap / 2.0 - size.y / 2.0, Color::new(1.0, 1.0, 1.0, b.color.a), DrawTextureParams { dest_size: Some(size), ..Default::default() });
                    gl_use_material(&self.mat);
                    pen += size.x + b.spacing * k;
                    continue;
                }
                let Some(g) = f.glyphs.get(&c) else { continue };
                if g.src.w > 1.0 {
                    let tex = if g.tex == 0 { &f.tex } else { &f.extra[g.tex - 1] };
                    // (A fallback font's glyph: its own padding, in its own scale.)
                    let (p, k) = if g.tex == 0 { (p, k) } else { (g.pad, k * g.scale) };
                    let src = Rect::new(g.src.x - p, g.src.y - p, g.src.w + 2.0 * p, g.src.h + 2.0 * p);
                    let (x, y) = (pen + (g.bearing.x / g.scale - p) * k, baseline - (g.bearing.y / g.scale + p) * k);
                    if let Some(corners) = b.gradient {
                        let (tw, th) = (tex.width(), tex.height());
                        let mul = |c: Color| Color::new(c.r * b.color.r, c.g * b.color.g, c.b * b.color.b, c.a * b.color.a);
                        let (w, h) = (src.w * k, src.h * k);
                        let (u0, v0, u1, v1) = (src.x / tw, src.y / th, (src.x + src.w) / tw, (src.y + src.h) / th);
                        draw_mesh(&Mesh {
                            vertices: vec![
                                Vertex::new(x, y, 0.0, u0, v0, mul(corners[0])),
                                Vertex::new(x + w, y, 0.0, u1, v0, mul(corners[1])),
                                Vertex::new(x, y + h, 0.0, u0, v1, mul(corners[2])),
                                Vertex::new(x + w, y + h, 0.0, u1, v1, mul(corners[3])),
                            ],
                            indices: vec![0, 1, 2, 1, 3, 2],
                            texture: Some(tex.clone()),
                        });
                    } else {
                        draw_texture_ex(tex, x, y, b.color, DrawTextureParams {
                            dest_size: Some(vec2(src.w * k, src.h * k)),
                            source: Some(src),
                            ..Default::default()
                        });
                    }
                }
                pen += (g.advance + b.spacing) * k;
            }
        }
        gl_use_default_material();
    }
}

pub struct Sprite {
    pub tex: std::rc::Rc<Texture2D>,
    /// left, bottom, right, top (pixels).
    pub border: [f32; 4],
    pub ppu: f32,
}

/// Sprites by name, loaded on first use from the exported atlases and extra texture folders.
pub struct Sprites {
    index: HashMap<String, (PathBuf, [f32; 4], f32)>,
    loaded: HashMap<String, Option<Sprite>>,
    fallbacks:HashMap<String,String>,
}

// UI PNGs always use the same linear, non-mipmapped sampling. Reuse uploads
// across screen-local sprite catalogs and aliases. Weak entries preserve the
// screens' existing lifetimes rather than retaining every visited store item.
#[derive(Default)]
struct UiTextures{
    paths:HashMap<PathBuf,blake3::Hash>,
    textures:HashMap<blake3::Hash,std::rc::Weak<Texture2D>>,
}
thread_local!{static UI_TEXTURES:std::cell::RefCell<UiTextures>=Default::default();}
fn shared_ui_texture(path:&Path)->Option<std::rc::Rc<Texture2D>>{
    shared_ui_texture_with(path,None)
}

pub(crate) fn shared_decoded_ui_texture(path:&Path,img:&Image)->Option<std::rc::Rc<Texture2D>>{
    shared_ui_texture_with(path,Some(img))
}

fn shared_ui_texture_with(path:&Path,decoded:Option<&Image>)->Option<std::rc::Rc<Texture2D>>{
    UI_TEXTURES.with(|cache|{
        let mut cache=cache.borrow_mut();
        if let Some(texture)=cache.paths.get(path).and_then(|key|cache.textures.get(key)).and_then(std::rc::Weak::upgrade){return Some(texture);}
        let bytes=std::fs::read(path).ok()?;let key=blake3::hash(&bytes);
        let texture=if let Some(texture)=cache.textures.get(&key).and_then(std::rc::Weak::upgrade){texture}else{
            let texture=std::rc::Rc::new(match decoded{Some(img)=>Texture2D::from_image(img),None=>Texture2D::from_image(&Image::from_file_with_format(&bytes,Some(ImageFormat::Png)).ok()?)});
            texture.set_filter(FilterMode::Linear);cache.textures.insert(key,std::rc::Rc::downgrade(&texture));texture
        };
        cache.paths.insert(path.to_owned(),key);Some(texture)
    })
}

/// Opt-in renderer smoke check: exercises actual GPU uploads after context creation.
pub fn verify_shared_ui_textures(root:&Path){
    let mut a=Sprites::new(root,&[]);let mut b=Sprites::new(root,&[]);
    let first=a.get("CoinIcon").expect("CoinIcon exported").tex.clone();
    let second=b.get("CoinIcon").expect("CoinIcon exported").tex.clone();
    let path=a.index.get("CoinIcon").unwrap().0.clone();
    let decoded=Image::from_file_with_format(&std::fs::read(&path).unwrap(),Some(ImageFormat::Png)).unwrap();
    assert!(std::rc::Rc::ptr_eq(&first,&shared_decoded_ui_texture(&path,&decoded).unwrap()),"decoded and lazy UI paths must share the upload");
    assert!(std::rc::Rc::ptr_eq(&first,&second),"screen catalogs must share one upload");
    let alias=b.index.iter().find(|(name,(path,_,_))|name.as_str()!="CoinIcon"&&a.index.get("CoinIcon").is_some_and(|(p,_,_)|p==path)).map(|(name,_)|name.clone()).expect("namespaced sprite alias");
    assert!(std::rc::Rc::ptr_eq(&first,&b.get(&alias).unwrap().tex),"aliases must share one upload");
    eprintln!("shared assets: UI catalog and alias upload checks passed");
}

impl Sprites {
    /// Indexes `<root>/sprites/<Atlas>/*.png` (with `_borders.json`) and each extra dir's PNGs.
    fn build_index(root: &Path, extra: &[PathBuf]) -> HashMap<String,(PathBuf,[f32;4],f32)> {
        let mut index = HashMap::new();
        // Sorted: a plain name shared by atlases goes to the same one on every platform.
        let mut atlases: Vec<_> = std::fs::read_dir(root.join("sprites")).into_iter().flatten().flatten().collect();
        atlases.sort_by_key(|a| a.file_name());
        for atlas in atlases {
            let dir = atlas.path();
            let meta: HashMap<String, Vec<f32>> = std::fs::read_to_string(dir.join("_borders.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().to_string();
                if let Some(stem) = name.strip_suffix(".png") {
                    let m = meta.get(stem);
                    let b = m.and_then(|v| v.get(..4)).map(|v| [v[0], v[1], v[2], v[3]]).unwrap_or([0.0; 4]);
                    let ppu = m.and_then(|v| v.get(4).copied()).unwrap_or(10.8);
                    index.entry(stem.to_string()).or_insert((f.path(), b, ppu));
                    // Also "Atlas/Name": atlases share sprite names (Bloons/Zebra, UiEmoteIcons/Zebra).
                    index.insert(format!("{}/{stem}", atlas.file_name().to_string_lossy()), (f.path(), b, ppu));
                }
            }
        }
        for dir in extra {
            for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().to_string();
                if let Some(stem) = name.strip_suffix(".png") {
                    index.insert(stem.to_string(), (f.path(), [0.0; 4], 10.8));
                }
            }
        }
        // Advanced Options' icon is ours (docs/DEVIATIONS.md): assets/brand/advanced-icon.png, baked by
        // tools/assets/make_advanced_icon.py, written beside the extracted sprites and used for the game's
        // AccessibilityIcon (the Settings button and the pause menu's).
        let ours = root.join("sprites").join("Ours");
        let icon = ours.join("AccessibilityIcon.png");
        if std::fs::read(&icon).ok().as_deref() != Some(ADVANCED_ICON_PNG) {
            let _ = std::fs::create_dir_all(&ours);
            let _ = std::fs::write(&icon, ADVANCED_ICON_PNG);
        }
        if icon.exists() {
            for key in ["AccessibilityIcon", "Ui/AccessibilityIcon"] {
                index.insert(key.to_string(), (icon.clone(), [0.0; 4], 10.8));
            }
        }
        for (name, png) in CUSTOM_SLOTS {
            let file = ours.join(format!("{name}.png"));
            if std::fs::read(&file).ok().as_deref() != Some(png) { let _ = std::fs::create_dir_all(&ours); let _ = std::fs::write(&file, png); }
            if file.exists() { index.insert(name.to_string(), (file, [0.0; 4], 10.8)); }
        }
        crate::mod_assets::register_sprites(root, &mut index);
        crate::custom_picture::init(root);
        index
    }

    pub fn new(root:&Path,extra:&[PathBuf])->Self{Self{index:Self::build_index(root,extra),loaded:HashMap::new(),fallbacks:HashMap::new()}}
    pub async fn load(root:&Path,extra:&[PathBuf])->Self{
        let root=root.to_owned();let extra=extra.to_vec();
        let index=crate::load_work::spawn(move||Self::build_index(&root,&extra)).await;
        Self{index,loaded:HashMap::new(),fallbacks:HashMap::new()}
    }

    /// Mods changed: forget the sprites loaded from the mods folder so they reload.
    pub fn clear_mod_files(&mut self) {
        let stale: Vec<String> = self.index.iter().filter(|(_, (p, _, _))| p.components().any(|c| c.as_os_str() == "mods")).map(|(n, _)| n.clone()).collect();
        for n in &stale {
            if let Some((path, _, _)) = self.index.get(n) {
                UI_TEXTURES.with(|cache| { cache.borrow_mut().paths.remove(path); });
            }
            self.loaded.remove(n);
        }
    }

    pub fn refresh_mod_files(&mut self, root: &Path) {
        self.clear_mod_files();
        crate::mod_assets::register_sprites(root, &mut self.index);
    }

    /// Index optional artwork without uploading offscreen mod icons.
    pub(crate) fn register_file(&mut self,name:&str,path:&Path,fallback:&str){
        UI_TEXTURES.with(|cache|{cache.borrow_mut().paths.remove(path);});
        self.index.insert(name.to_owned(),(path.to_owned(),[0.0;4],10.8));
        self.fallbacks.insert(name.to_owned(),fallback.to_owned());self.loaded.remove(name);
    }

    /// A sprite of this name exists.
    pub fn has(&self, name: &str) -> bool {
        self.record(name).is_some() || crate::custom_picture::lookup(name).is_some()
    }

    /// The file behind a name. An atlas-qualified name ("Ui/PowersIcon", a prefab's own sprite)
    /// whose atlas wasn't exported falls back to the plain name.
    fn record(&self, name: &str) -> Option<&(PathBuf, [f32; 4], f32)> {
        self.index.get(name).or_else(|| self.index.get(name.rsplit_once('/')?.1))
    }

    /// Own the preparation records so another UI can keep drawing while these
    /// textures decode/upload. At most four decoded images are in flight.
    pub fn prepare(&self, names: &[String]) -> std::pin::Pin<Box<dyn std::future::Future<Output=Vec<(String, Option<Sprite>)>>>> {
        let records: Vec<_> = names.iter().filter(|name| !self.loaded.contains_key(*name))
            .filter_map(|name| self.record(name).map(|record| (name.clone(), record.clone()))).collect();
        Box::pin(async move {
            let mut prepared = Vec::with_capacity(records.len());
            let mut budget = crate::load_work::Budget::new();
            for chunk in records.chunks(4) {
                let jobs: Vec<_> = chunk.iter().map(|(_, (path, _, _))| {
                    let path = path.clone();
                    crate::load_work::spawn(move || {
                        let bytes = std::fs::read(path).ok()?;
                        let key = blake3::hash(&bytes);
                        let image = Image::from_file_with_format(&bytes, Some(ImageFormat::Png)).ok()?;
                        Some((key, image))
                    })
                }).collect();
                for ((name, (path, border, ppu)), job) in chunk.iter().zip(jobs) {
                    let sprite = match job.await {
                        Some((key, image)) => {
                            let existing = UI_TEXTURES.with(|cache| cache.borrow().textures.get(&key).and_then(std::rc::Weak::upgrade));
                            let texture = match existing {
                                Some(texture) => texture,
                                None => std::rc::Rc::new(crate::render3d::upload_cooperative(&image, false).await),
                            };
                            UI_TEXTURES.with(|cache| {
                                let mut cache = cache.borrow_mut();
                                cache.paths.insert(path.clone(), key);
                                cache.textures.insert(key, std::rc::Rc::downgrade(&texture));
                            });
                            Some(Sprite { tex: texture, border: *border, ppu: *ppu })
                        }
                        None => None,
                    };
                    prepared.push((name.clone(), sprite));
                    budget.checkpoint().await;
                }
            }
            prepared
        })
    }

    pub fn install_prepared(&mut self, sprites: Vec<(String, Option<Sprite>)>) {
        for (name, sprite) in sprites { self.loaded.entry(name).or_insert(sprite); }
    }

    pub fn get(&mut self, name: &str) -> Option<&Sprite> {
        if !self.loaded.contains_key(name) {
            if std::env::var_os("RRBTD6_UI_MISS_TRACE").is_some() { eprintln!("ui-lazy-load: {name}"); }
            // (A custom profile picture: a file in the picture cache, which may arrive later; until then not remembered as missing.)
            let record = self.record(name).cloned().or_else(|| crate::custom_picture::lookup(name));
            if record.is_none() && rrbtd6_coop::pictures::is_sprite_name(name) { return None; }
            let s = record.and_then(|(path, border, ppu)| {
                let tex = shared_ui_texture(&path)?;
                Some(Sprite { tex, border, ppu })
            });
            let s=s.or_else(||{
                let fallback=self.fallbacks.get(name)?.clone();
                self.get(&fallback).map(|s|Sprite{tex:s.tex.clone(),border:s.border,ppu:s.ppu})
            });
            self.loaded.insert(name.to_string(), s);
        }
        self.loaded[name].as_ref()
    }
}

/// Draws `t` stretched into `r` (screen px), optionally sliced with borders given in screen px,
/// mirrored per axis.
pub fn draw_sliced(t: &Texture2D, r: Rect, border_px: [f32; 4], border_dst: [f32; 4], fill_center: bool, tint: Color, flip: [bool; 2]) {
    let (tw, th) = (t.width(), t.height());
    let [l, b, rr, top] = border_px;
    let [dl, db, dr, dt] = border_dst;
    let fit = |a: f32, c: f32, total: f32| {
        let k = if a + c > total && a + c > 0.0 { total / (a + c) } else { 1.0 };
        (a * k, c * k)
    };
    let (cl, cr) = fit(dl, dr, r.w);
    let (ct, cb) = fit(dt, db, r.h);
    let cols = [(0.0, l, cl), (l, tw - l - rr, r.w - cl - cr), (tw - rr, rr, cr)];
    let rows = [(0.0, top, ct), (top, th - top - b, r.h - ct - cb), (th - b, b, cb)];
    let mut y = r.y;
    for (j, &(sy, sh, dh)) in rows.iter().enumerate() {
        let mut x = r.x;
        for (i, &(sx, sw, dw)) in cols.iter().enumerate() {
            if sw > 0.0 && sh > 0.0 && dw > 0.0 && dh > 0.0 && (fill_center || i != 1 || j != 1) {
                let dx = if flip[0] { 2.0 * r.x + r.w - x - dw } else { x };
                let dy = if flip[1] { 2.0 * r.y + r.h - y - dh } else { y };
                draw_texture_ex(t, dx, dy, tint, DrawTextureParams {
                    dest_size: Some(vec2(dw, dh)),
                    source: Some(Rect::new(sx, sy, sw, sh)),
                    flip_x: flip[0],
                    flip_y: flip[1],
                    ..Default::default()
                });
            }
            x += dw;
        }
        y += dh;
    }
}

/// Upgrade icon sprite name for an upgrade ("Crossbow Master" -> "CrossBowMasterUpgradeIcon"),
/// matched case-insensitively against the exported icons.
pub fn icon_key(s: &str) -> String {
    s.trim_end_matches("UpgradeIcon").chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase()
}

/// The icon for upgrade `name` (tier `tier`, 0-based, on `path`) of tower `tower`. Some upgrades
/// carry the tower's name ("Alchemist Faster Throwing") while their icon doesn't
/// (FasterThrowingUpgradeIcon); the Desperado's icons are named by tier code, exported as
/// Desperado100UpgradeIcon.
/// Upgrades whose icon file has another name (INFERRED from each tower's UpgradeIcons folder: the
/// one icon left over; UpgradeModel.icon is a sprite GUID the catalogs don't resolve).
const ICON_ALIASES: &[(&str, &str)] = &[
    ("Large Calibre", "LongCalibre"),
    ("Supply Drop", "CashDrop"),
    ("Spectre", "Specter"),
    ("Centered Path", "FlightOrders"),
    ("Hydra Rocket Pods", "HydraRockets"),
    ("Monkeyopolis", "Metropolis"),
    ("Pouakai", "PouakaiUpgradeIcon"),
];

/// UpgradeModel.icon sprite by upgrade name (ui/runtime/upgrade_icons.json), set when the HUD loads.
pub static UPGRADE_ICONS: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();

pub fn find_icon(icons: &std::collections::HashMap<String, String>, name: &str, tower: &str, path: usize, tier: usize) -> Option<String> {
    // The upgrade's own icon reference first; the name matching below only covers what wasn't exported.
    // (Only when that sprite was exported: a stale entry falls through to the name matching.)
    if let Some(icon) = UPGRADE_ICONS.get().and_then(|m| m.get(name)).and_then(|i| icons.get(&icon_key(i))) {
        return Some(icon.clone());
    }
    // The tower's own copy of a name several towers share ("TackShooter__FasterShooting...").
    let folder = match tower {
        "DartlingGunner" => "DartlingMonkey",
        "Druid" => "DruidMonkey",
        "Skywarden" => "SkyWarden",
        t => t,
    };
    // ...also by the name without its tower prefix ("Buccaneer-Faster Shooting",
    // "Mortar Faster Reload").
    let bare = name.split_once('-').map(|x| x.1).or_else(|| {
        name.split_once(' ').filter(|(w, _)| w.len() > 3 && tower.to_lowercase().starts_with(&w.to_lowercase())).map(|x| x.1)
    });
    for n in std::iter::once(name).chain(bare) {
        if let Some(i) = icons.get(&icon_key(&format!("{folder}{n}"))) {
            return Some(i.clone());
        }
    }
    if let Some((_, a)) = ICON_ALIASES.iter().find(|(n, _)| *n == name)
        && let Some(i) = icons.get(&icon_key(a)) {
            return Some(i.clone());
        }
    let mut code = [b'0'; 3];
    if path < 3 {
        code[path] = b'1' + tier.min(8) as u8;
    }
    icons
        .get(&icon_key(name))
        .or_else(|| name.split_once(' ').and_then(|(_, rest)| icons.get(&icon_key(rest))))
        // "Buccaneer-Faster Shooting": FasterShootingUpgradeIcon.
        .or_else(|| name.split_once('-').and_then(|(_, rest)| icons.get(&icon_key(rest))))
        .or_else(|| icons.get(&icon_key(&format!("{tower}{}", String::from_utf8_lossy(&code)))))
        // "DartMonkey Paragon": DartMonkeyParagonIcon.
        .or_else(|| icons.get(&format!("{}icon", icon_key(name))))
        // The game's own misspellings ("GuildedMagic" for Guided Magic): one letter off.
        .or_else(|| {
            let k = icon_key(name);
            (k.len() > 6).then(|| icons.iter().find(|(n, _)| one_edit(n, &k)).map(|(_, v)| v)).flatten()
        })
        // Shortened icon names ("XXXL Trap": XXXLUpgradeIcon): the longest icon name the
        // upgrade name starts with.
        .or_else(|| {
            let k = icon_key(name);
            icons.iter().filter(|(n, _)| n.len() >= 4 && k.starts_with(n.as_str())).max_by_key(|(n, _)| n.len()).map(|(_, v)| v)
        })
        .cloned()
}

/// `a` and `b` differ by at most one inserted, deleted or changed character.
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (s, l) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if l.len() - s.len() > 1 {
        return false;
    }
    let p = s.iter().zip(l).take_while(|(x, y)| x == y).count();
    if s.len() == l.len() {
        s[p..].iter().skip(1).eq(l[p..].iter().skip(1))
    } else {
        s[p..] == l[p + 1..]
    }
}

/// Ability icon stems whose sprite name differs from `AbilityModel.displayName` / upgrade name
/// (verified against `research/dumps/towers/*`, `local_extracted/catalog_sprite_paths.json`, and
/// `local_extracted/ui/upgrades/`).
const ABILITY_ALIASES: &[(&str, &str)] = &[
    // Bloonscrapper 040 / 050
    ("ScrapCash", "AAIcon004ScrapCash"),
    ("ScrapT5Cash", "AAIcon004ScrapCash"),
    ("ScrapProjectile", "AAIcon004ScrapProjectile"),
    ("ScrapT5Projectile", "AAIcon005ScrapProjectile"),
    // SniperMonkey 040 / 050 supply drop & ammo swap
    ("Supply Drop", "CashDropT4AAIcon"),
    ("Supply Drop 5", "CashDropT5AAIcon"),
    ("AmmoSwap", "AmmoDropT4AAIcon"),
    ("Tier5AmmoSwap", "AmmoDropT5AAIcon"),
    // DartlingGunner 050
    ("RocketStormMAD", "MADUpgradeIconAA"),
    // Desperado 040 / 050
    ("TakeAim2", "TakeAimAATier4Icon"),
    ("Marked To Pop2", "MarkedToPopAATier5Icon"),
    // Mermonkey 040 / 050
    ("MermonkyAbility", "RogueWaveAAIcon"),
    ("MermonkyAbilityBig", "RogueWaveUpgradedAAIcon"),
    // Inherited T4->T5 upgrades whose ability entry keeps the T4 upgrade name
    ("Plasma Monkey Fan Club", "PlasmaMonkeyFanClubUpgradeIcon"),
    ("Monkey-Nomics", "MonkeyNomicsUpgradeIcon"),
    ("Moab Eliminator", "MoabEliminatorUpgradeIcon"),
    ("Glue Storm", "GlueStormUpgradeIcon"),
    ("Homeland Defense", "HomelandDefenseUpgradeIcon"),
    ("Ultraboost", "UltraboostUpgradeIcon"),
    // Paragons
    ("Indomitable Surface-to-Air Ballistic Missile", "BombParagonOblivionMissileSiloAA"),
    ("Primordial Wrath", "RootOfAllNatureWrathIconAA"),
    ("SentryParagonSpawner", "SentryGreenAAIcon"),
    ("Paragon Overclock", "PowerGloveAAIcon"),
    ("Eclipse of Fimbulwinter", "EclipseAA"),
    ("Large BAD Harpoon", "NavarchOfTheSeasAAIcon"),
    ("SniperParaogonAmmoSwap", "ParagonAmmoSwapAAIcon"),
    ("Controlled Burst", "SpikeFactoryParagonControlledBurstAA"),
    ("Spikeageddon", "SpikeFactoryParagonSpikeageddonAA"),
    ("Eruption", "TackShooterParagonEruptionAA"),
    ("Meteor Impact", "TackShooterParagonMeteorAA"),
    // NinjaMonkey 040 / 050
    ("Sabotage", "BloonSabotageUpgradeIcon"),
    ("Grand Sabotage", "GrandSaboteurUpgradeIcon"),
    // WizardMonkey 040 / 050
    ("Summon Pheonix", "SummonPhoenixUpgradeIcon"),
    ("Summon Lord Phoenix", "WizardLordPhoenixUpgradeIcon"),
    // SuperMonkey 003 / 004 Darkshift
    ("Darkshift", "DarkKnightUpgradeIconAA"),
    ("ChampionDarkshift", "DarkChampionUpgradeIconAA"),
    // Alchemist 050
    ("Total Transforming Tonic", "TotalTransformationUpgradeIconAA"),
    // HeliPilot 040
    ("Redeploy", "DeployUpgradeIconAA"),
    ("Support Drop", "SupportChinookUpgradeIconAA"),
    // Skywarden 040 / 050 (SkyWarden only exports the 15 upgrade icons)
    ("ThunderCharge", "ThundersDecree"),
    ("BigThunderAbility", "StormwrathArchon"),
    // MonkeySub 050
    ("Preemp First Strike Capability", "PreEmptiveStrikeAAIcon"),
    // MonkeyBuccaneer 040 / 050
    ("MOAB Takedown", "MonkeyPiratesUpgradeIconAA"),
    ("ZOMG Takedown", "PirateLordUpgradeIconAA"),
    // Heroes (`hero_levels.json` and HUD ability bar)
    ("Syphon Funding", "SyphonfundsIconAA"),
    ("Blast Chain Ability", "BlastChainAA"),
    ("Leaping Sword Attack", "LeapingSwordAA"),
    ("Frostbite", "HypothermiaAA"),
    ("Transform Ability", "TransformationAA"),
];

/// Resolves an ability's icon sprite stem from the `...AA` map or verified aliases backed by `icons`.
pub fn find_ability_icon(
    ability_icons: &std::collections::HashMap<String, String>,
    icons: &std::collections::HashMap<String, String>,
    name: &str,
) -> Option<String> {
    let k = icon_key(name);
    if k.is_empty() {
        return None;
    }
    ability_icons.get(&k).cloned().or_else(|| {
        ABILITY_ALIASES
            .iter()
            .find(|(alias, _)| icon_key(alias) == k)
            .and_then(|(_, stem)| icons.get(&icon_key(stem)).cloned())
    })
}

#[cfg(test)]
mod ability_icon_tests {
    use super::*;

    #[test]
    fn bloonscrapper_and_alias_ability_icons_resolve() {
        let mut icons = std::collections::HashMap::new();
        let mut ability_icons = std::collections::HashMap::new();
        for (_, stem) in ABILITY_ALIASES {
            icons.insert(icon_key(stem), (*stem).to_string());
        }
        ability_icons.insert("rallyingroar".to_string(), "RallyingRoarAA".to_string());

        assert_eq!(find_ability_icon(&ability_icons, &icons, "ScrapCash").as_deref(), Some("AAIcon004ScrapCash"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "ScrapProjectile").as_deref(), Some("AAIcon004ScrapProjectile"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "ScrapT5Cash").as_deref(), Some("AAIcon004ScrapCash"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "ScrapT5Projectile").as_deref(), Some("AAIcon005ScrapProjectile"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "RocketStormMAD").as_deref(), Some("MADUpgradeIconAA"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "TakeAim2").as_deref(), Some("TakeAimAATier4Icon"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "MermonkyAbility").as_deref(), Some("RogueWaveAAIcon"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "MermonkyAbilityBig").as_deref(), Some("RogueWaveUpgradedAAIcon"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "Eclipse of Fimbulwinter").as_deref(), Some("EclipseAA"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "Eruption").as_deref(), Some("TackShooterParagonEruptionAA"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, "Rallying Roar").as_deref(), Some("RallyingRoarAA"));
        assert_eq!(find_ability_icon(&ability_icons, &icons, ""), None);

        let mut upgrade_icons = std::collections::HashMap::new();
        upgrade_icons.insert(icon_key("PouakaiUpgradeIcon"), "PouakaiUpgradeIcon".to_string());
        assert_eq!(
            find_icon(&upgrade_icons, "Pouakai", "BeastHandler", 2, 4).as_deref(),
            Some("PouakaiUpgradeIcon")
        );
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/ui/upgrades")]
    fn all_ability_aliases_exist_in_extracted_upgrades() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted/ui/upgrades");
        let mut icons = std::collections::HashMap::new();
        let mut ability_icons = std::collections::HashMap::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let f = e.file_name().to_string_lossy().to_string();
            if let Some(stem) = f.strip_suffix(".png") {
                icons.insert(icon_key(stem), stem.to_string());
                if stem.contains("AA") {
                    let k = icon_key(&stem.replace("UpgradeIcon", "").replace("Icon", "").replace("AA", ""));
                    ability_icons.entry(k).or_insert_with(|| stem.to_string());
                }
            }
        }
        for (name, expected_stem) in ABILITY_ALIASES {
            assert_eq!(
                find_ability_icon(&ability_icons, &icons, name).as_deref(),
                Some(*expected_stem),
                "missing or mismatched icon for ability {name:?}"
            );
        }
    }
}

#[cfg(test)]
mod font_chain_tests {
    use super::*;

    fn write(dir: &Path, point: f64, fallbacks: &[&str], glyphs: serde_json::Value) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("font.json"), serde_json::json!({"point_size": point, "padding": 5, "atlas": [64, 64],
            "ascent": 30, "descent": -8, "line_height": 40, "glyphs": glyphs, "fallbacks": fallbacks}).to_string()).unwrap();
    }

    #[test]
    fn cjk_glyph_resolves_through_the_fallback_font() {
        let root = std::env::temp_dir().join(format!("rrbtd6_fonts_{}", std::process::id())).join("fonts/lang");
        // A Latin-only primary whose fallback holds the CJK glyph at another point size.
        write(&root.join("Main/body"), 40.0, &["Cjk/body", "Extras"], serde_json::json!({"65": [0, 0, 10, 10, 1, 9, 12]}));
        write(&root.join("Cjk/body"), 20.0, &["Extras"], serde_json::json!({"20013": [10, 0, 20, 20, 2, 18, 22], "65": [0, 0, 1, 1, 0, 0, 1]}));
        write(&root.join("Extras"), 40.0, &[], serde_json::json!({"8734": [0, 30, 8, 8, 0, 8, 9]}));
        let chain = font_chain(&root.join("Main/body"));
        assert_eq!(chain.len(), 3, "each font once, depth first");
        let g = chain_glyphs(&chain);
        assert_eq!(g[&'A'].tex, 0, "the font's own glyph first");
        let cjk = &g[&'中'];
        assert_eq!((cjk.tex, cjk.scale), (1, 2.0));
        assert_eq!(cjk.advance, 44.0, "in the primary font's units");
        assert_eq!(g[&'∞'].tex, 2);
        let _ = std::fs::remove_dir_all(root.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn exported_cjk_fonts_draw_their_tables_and_ours() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted");
        if !root.join("fonts/lang/ChineseSimplified/body/font.json").is_file() {
            return;
        }
        let g = chain_glyphs(&font_chain(&root.join("fonts/lang/ChineseSimplified/body")));
        assert_eq!(g[&'猴'].tex, 0);
        // CurrencyExtras (the CJK fonts' fallback) draws what the CJK atlas lacks.
        let extras = chain_glyphs(&font_chain(&root.join("fonts/lang/CurrencyExtras")));
        let only_fallback = extras.keys().find(|c| g.get(c).is_some_and(|x| x.tex == 1)).copied();
        assert!(only_fallback.is_some(), "a CurrencyExtras glyph resolves through the fallback");
        // Every translation of ours draws in its language's fonts.
        let mut gaps = Vec::new();
        for l in crate::lang::LANGUAGES.iter() {
            for kind in ["title", "body"] {
                let g = chain_glyphs(&font_chain(&crate::lang::font_dir_for(&root, &format!("fonts/{kind}"), l)));
                for (english, _) in crate::lang_ours::OURS {
                    let t = crate::lang::ours_in(english, l);
                    let missing: String = t.chars().filter(|c| !c.is_whitespace() && !g.contains_key(c)).collect();
                    if !missing.is_empty() { gaps.push(format!("{} {kind}: {english:?} lacks {missing:?}", l.name)); }
                }
            }
        }
        assert!(gaps.is_empty(), "translations the fonts can't draw:\n{}", gaps.join("\n"));
    }
}

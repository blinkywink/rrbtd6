//! BTD6 58.0 Icon Studio icons (a mod's `manifest.icon`, ModIconModel), drawn from the player's own
//! extracted art (docs/dev/COMMUNITY_MODS.md, "Icons").
//!
//! A port of `ModIconRenderer.Build` (58.0 Steam build, Ghidra decompiles under
//! research/dumps/decomp/ModIconRenderer, ModIconPresets, StickerArt, RadialFade, IconTextMaterial,
//! IconTextCurve). The icon is a UI tree in BTD6; here it is composed on the CPU into one image:
//!
//! - **Area**: `IconArea` is `round(ModIconModel.Aspect * 394)` x 394 (Aspect = 0x3fdc816f,
//!   1.72270...: 679 x 394), y up, pivot in the middle.
//! - **Background** (`BuildBackground`): `ModIconPresets.Resolve(bg, bgShade)` -> a top / bottom
//!   colour pair: the preset (`Backgrounds`, below; a "#RRGGBB" custom colour is both), its flat mid
//!   colour when not shaded, or `Shaded(colour)` when shaded and top == bottom. `CreateTexture`
//!   fills 441 x 256 (a pattern) or 64 x 64 texels with the diagonal gradient (top-left = top,
//!   bottom-right = bottom; "radial": by distance from the middle), lifting pattern texels 12 % to
//!   white (sunburst 16 rays, stripes 7, dots 0.14 apart r 0.042), stretched over the area
//!   (bilinear, clamped). `bgArt`, a sprite reference, is stretched over it.
//! - **Layers** in order, hidden ones skipped (`PlaceElement`): centre at
//!   `((x - 0.5) * W, (0.5 - y) * 394)`, rotation `-rot` degrees, scale `(flipX ? -1 : 1, flipY ? -1 : 1)`,
//!   alpha `clamp01(opacity)` (`ApplyOpacity`).
//!   - Sprite (`BuildSprite`, `SizeToSpriteAsync`, `BoxOf`): side `max(sz, 0.01) * 394 * max(scale, 0)`;
//!     box `(side, side / a)` with `a = clamp(aspect > 0 ? aspect : spriteW / spriteH, 0.1, 10)`.
//!     When a fade, tint, outline, shadow or aspect is set the sticker is baked first
//!     (`StickerArt.Bake`): fade, HSV tint (`h = tint.h, s *= tint.s, v *= tint.v`), then on a canvas
//!     padded by `ceil(outline + drop) + 1` texels: the shadow (#20140F at 45 %, the shape moved
//!     `round(0.035 * max(w, h))` right and down), the outline (`0.04 * max(w, h)` texels around the
//!     alpha >= 0.5 shape, exact Euclidean distance) and the sprite over them; the box grows by the
//!     padding.
//!   - Text (`BuildText`, `StyleText`, `TextSize`, `IconTextMaterial`, `IconTextCurve`): Luckiest Guy
//!     (Btd6FontTitleSDF) at `394 * 0.15 * scale`, centred, one line, `spacing` in TMP em / 100. The
//!     style (`font`) is a TMP material "Btd6FontTitleSDF<font>" (FancyYellow, HeroBlue, ...; read
//!     from the exported prefabs) whose face wins over `color`; without one the plain material:
//!     face = `color`, a 0.25 outline when `outline` is a colour, a #20140F underlay (0, -0.4,
//!     dilate 0.4) with `shadow`. `curve` bends the line on an arc of `|curve| * pi` radians.
//!
//! Sprite references are SpriteReference strings: "Atlas[Name]" (an atlas sprite) or a 32-digit
//! asset GUID (catalog_sprites.json names it); both resolve to the exported PNGs under
//! local_extracted (sprites/<Atlas>/, ui/**). Missing art leaves that layer out.
//!
//! Not modelled (no decompile detail yet): StickerArt's MaxSize downscale before baking and the
//! exact fade radius (RadialFade.Falloff's inner radius is taken as 1 - fade).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// ModIconModel.Aspect (static readonly, .cctor stores 0x3fdc816f).
pub const ASPECT: f32 = 1.722_700_3;
/// ModIconRenderer: the icon area's height in UI units.
pub const AREA_H: f32 = 394.0;
pub fn area_w() -> f32 {
    (ASPECT * AREA_H).round()
}

// ---- The model (ModIconModel / ModIconLayer as packages write them) ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sprite,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rot: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    pub size: f32,
    pub fade: f32,
    pub opacity: f32,
    pub outline: String,
    pub shadow: bool,
    pub sprite: String,
    pub tint: String,
    pub aspect: f32,
    pub text: String,
    pub font: String,
    pub color: String,
    pub spacing: f32,
    pub curve: f32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Icon {
    pub bg: String,
    pub shade: bool,
    pub pattern: String,
    pub art: String,
    pub layers: Vec<Layer>,
}

impl Icon {
    /// A package's `manifest.icon` (or community.json's compact copy, the same member names).
    /// None when it has nothing to show (ModIconModel.HasContent: layers or art; a plain
    /// background alone still draws).
    pub fn parse(v: &serde_json::Value) -> Option<Icon> {
        let o = v.as_object()?;
        let s = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_owned();
        let mut icon = Icon { bg: s("bg"), shade: o.get("bgShade").and_then(|x| x.as_bool()).unwrap_or(true), pattern: s("bgPattern"), art: s("bgArt"), layers: Vec::new() };
        for l in o.get("layers").and_then(|x| x.as_array()).into_iter().flatten().take(64) {
            let Some(m) = l.as_object() else { continue };
            if m.get("hidden").and_then(|x| x.as_bool()) == Some(true) { continue; }
            let kind = match m.get("kind") {
                Some(serde_json::Value::String(k)) if k == "Sprite" => Kind::Sprite,
                Some(serde_json::Value::String(k)) if k == "Text" => Kind::Text,
                Some(serde_json::Value::Number(n)) if n.as_i64() == Some(0) => Kind::Sprite,
                Some(serde_json::Value::Number(n)) if n.as_i64() == Some(1) => Kind::Text,
                _ => continue,
            };
            let f = |k: &str, d: f32| m.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).filter(|x| x.is_finite()).unwrap_or(d);
            let b = |k: &str| m.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
            let t = |k: &str| m.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_owned();
            icon.layers.push(Layer {
                kind, x: f("x", 0.5), y: f("y", 0.5), scale: f("scale", 1.0), rot: f("rot", 0.0), flip_x: b("flipX"), flip_y: b("flipY"),
                size: f("sz", 0.45), fade: f("fade", 0.0), opacity: f("opacity", 1.0), outline: t("outline"), shadow: b("shadow"),
                sprite: t("sprite"), tint: t("tint"), aspect: f("aspect", 0.0), text: t("text").chars().take(64).collect(), font: t("font"),
                color: t("color"), spacing: f("spacing", 0.0), curve: f("curve", 0.0),
            });
        }
        if icon.bg.is_empty() && icon.layers.is_empty() && icon.art.is_empty() { return None; }
        Some(icon)
    }

    /// A stable key for caching the composed image.
    pub fn key(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(format!("{self:?}").as_bytes());
        h.update(b"mod_icon v1");
        h.finalize().to_hex()[..16].to_owned()
    }
}

// ---- Colours ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgbaf {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
const WHITE: Rgbaf = Rgbaf { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };

/// ColorUtility.TryParseHtmlString for "#RGB", "#RRGGBB", "#RRGGBBAA" (what the studio writes).
pub fn parse_color(s: &str) -> Option<Rgbaf> {
    let h = s.strip_prefix('#')?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let v = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok().map(|x| if n == 1 { x * 17 } else { x } as f32 / 255.0);
    match h.len() {
        3 => Some(Rgbaf { r: v(0, 1)?, g: v(1, 1)?, b: v(2, 1)?, a: 1.0 }),
        4 => Some(Rgbaf { r: v(0, 1)?, g: v(1, 1)?, b: v(2, 1)?, a: v(3, 1)? }),
        6 => Some(Rgbaf { r: v(0, 2)?, g: v(2, 2)?, b: v(4, 2)?, a: 1.0 }),
        8 => Some(Rgbaf { r: v(0, 2)?, g: v(2, 2)?, b: v(4, 2)?, a: v(6, 2)? }),
        _ => None,
    }
}

/// UnityEngine.Color.RGBToHSV.
pub fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (h, s, v);
    if b > g && b > r {
        (h, s, v) = rgb_hsv_helper(4.0, b, r, g);
    } else if g > r {
        (h, s, v) = rgb_hsv_helper(2.0, g, b, r);
    } else {
        (h, s, v) = rgb_hsv_helper(0.0, r, g, b);
    }
    (h, s, v)
}
fn rgb_hsv_helper(offset: f32, dominant: f32, c1: f32, c2: f32) -> (f32, f32, f32) {
    let v = dominant;
    if v == 0.0 { return (0.0, 0.0, 0.0); }
    let small = c1.min(c2);
    let diff = v - small;
    if diff <= 0.0 { return (0.0, 0.0, v); }
    let s = diff / v;
    let mut h = offset + (c1 - c2) / diff;
    h /= 6.0;
    if h < 0.0 { h += 1.0; }
    (h, s, v)
}
/// UnityEngine.Color.HSVToRGB(h, s, v, hdr: true).
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    if s == 0.0 { return (v, v, v); }
    if v == 0.0 { return (0.0, 0.0, 0.0); }
    let t = h * 6.0;
    let i = t.floor();
    let f = t - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let u = v * (1.0 - s * (1.0 - f));
    match i as i32 {
        0 | 6 => (v, u, p),
        1 => (q, v, p),
        2 => (p, v, u),
        3 => (p, q, v),
        4 => (u, p, v),
        5 => (v, p, q),
        -1 => (v, p, q),
        _ => (v, u, p),
    }
}
/// Color -> Color32 (rounded, clamped).
fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

// ---- Backgrounds (ModIconPresets) ----

/// ModIconPresets.Backgrounds (.cctor): id, top, bottom. A solid preset is both.
pub const BACKGROUNDS: [(&str, &str, &str); 9] = [
    ("g-green", "#A8E05A", "#3F9D1D"), ("g-blue", "#7CD0FF", "#1F6DD0"), ("g-sunset", "#FFD24D", "#F4772A"),
    ("g-berry", "#C58CFF", "#7A3FD4"), ("g-bubble", "#FF9ECF", "#EF4D8D"), ("s-cream", "#F5F1E6", "#F5F1E6"),
    ("s-sun", "#FFCF3F", "#FFCF3F"), ("s-navy", "#1B3A5E", "#1B3A5E"), ("s-red", "#FF6A5E", "#FF6A5E"),
];
/// ModIconPresets.Patterns.
pub const PATTERNS: [&str; 4] = ["sunburst", "stripes", "dots", "radial"];

/// ModIconPresets.Resolve(bg, shaded): (top, bottom).
pub fn resolve_background(bg: &str, shaded: bool) -> (Rgbaf, Rgbaf) {
    let preset = BACKGROUNDS.iter().find(|p| p.0 == bg).map(|p| (parse_color(p.1).unwrap_or(WHITE), parse_color(p.2).unwrap_or(WHITE)))
        .or_else(|| parse_color(bg).map(|c| (c, c)))
        .unwrap_or_else(|| (parse_color(BACKGROUNDS[0].1).unwrap_or(WHITE), parse_color(BACKGROUNDS[0].2).unwrap_or(WHITE)));
    let (top, bottom) = preset;
    let mid = |a: f32, b: f32| (b - a) * 0.5 + a;
    if !shaded {
        let flat = Rgbaf { r: mid(top.r, bottom.r), g: mid(top.g, bottom.g), b: mid(top.b, bottom.b), a: mid(top.a, bottom.a) };
        return (flat, flat);
    }
    let d = (top.r - bottom.r).powi(2) + (top.g - bottom.g).powi(2) + (top.b - bottom.b).powi(2) + (top.a - bottom.a).powi(2);
    if d < 1e-10 {
        // ModIconPresets.Shaded: lighter, less saturated top; deeper, darker bottom.
        let (h, s, v) = rgb_to_hsv(top.r, top.g, top.b);
        let (r1, g1, b1) = hsv_to_rgb(h, s * 0.7, (1.0 - v) * 0.5 + v);
        let (r2, g2, b2) = hsv_to_rgb(h, (1.0 - s) * 0.4 + s, v * 0.8);
        return (Rgbaf { r: r1, g: g1, b: b1, a: 1.0 }, Rgbaf { r: r2, g: g2, b: b2, a: 1.0 });
    }
    (top, bottom)
}

/// ModIconPresets.RadialAlong.
fn radial_along(u: f32, v: f32, aspect: f32) -> f32 {
    let d = (((u - 0.5) * aspect).powi(2) + (v - 0.5).powi(2)).sqrt();
    (d / (aspect * 0.25 * aspect + 0.25).sqrt()).clamp(0.0, 1.0)
}

/// ModIconPresets.Lifted: the pattern's lighter texels (u, v in 0..1, v up).
fn lifted(pattern: &str, u: f32, v: f32, aspect: f32) -> bool {
    use std::f32::consts::PI;
    match pattern {
        "sunburst" => {
            let a = (v - 0.5).atan2((u - 0.5) * aspect);
            let k = (((a + PI) / (2.0 * PI)) * 16.0).floor() as i64;
            k & 1 == 0
        }
        "stripes" => ((u * aspect + v) * 7.0).floor() as i64 & 1 == 0,
        "dots" => {
            let s = 0.14;
            let row = (v / s).floor();
            let off = if (row as i64) & 1 == 1 { 0.5 } else { 0.0 };
            let dy = v - (row + 0.5) * s;
            let col = ((u * aspect) / s - off).floor();
            let dx = u * aspect - (col + 0.5 + off) * s;
            dx * dx + dy * dy < 0.001_764
        }
        _ => false,
    }
}

/// ModIconPresets.CreateTexture: (width, height, straight RGBA texels, rows top-down).
pub fn background_texture(top: Rgbaf, bottom: Rgbaf, pattern: &str) -> (usize, usize, Vec<Rgbaf>) {
    let is_pattern = PATTERNS.contains(&pattern);
    let (w, h) = if is_pattern { ((ASPECT * 256.0).round() as usize, 256) } else { (64, 64) };
    let mut px = vec![WHITE; w * h];
    for row in 0..h {
        // Unity texel row y counts up from the bottom.
        let y = h - 1 - row;
        for x in 0..w {
            let (u, v) = (x as f32 / (w as f32 - 1.0), y as f32 / (h as f32 - 1.0));
            let t = if pattern == "radial" { radial_along(u, v, ASPECT) } else { (u + (1.0 - v)) * 0.5 }.clamp(0.0, 1.0);
            let mut c = Rgbaf { r: (bottom.r - top.r) * t + top.r, g: (bottom.g - top.g) * t + top.g, b: (bottom.b - top.b) * t + top.b, a: (bottom.a - top.a) * t + top.a };
            if is_pattern && lifted(pattern, u, v, ASPECT) {
                let l = |c: f32| (1.0 - c) * 0.12 + c;
                c = Rgbaf { r: l(c.r), g: l(c.g), b: l(c.b), a: l(c.a) };
            }
            px[row * w + x] = c;
        }
    }
    (w, h, px)
}

// ---- Images ----

/// Straight-alpha RGBA8, rows top-down.
#[derive(Clone, Debug, PartialEq)]
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// The composed icon: premultiplied RGBA in 0..1, rows top-down.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 4]>,
}
impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h] }
    }
    /// Source-over with a premultiplied colour.
    fn over(&mut self, i: usize, c: [f32; 4]) {
        let d = &mut self.px[i];
        let k = 1.0 - c[3];
        for j in 0..4 { d[j] = c[j] + d[j] * k; }
    }
    /// Straight RGBA8 (for PNG), rows top-down.
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            let a = p[3].clamp(0.0, 1.0);
            let un = |c: f32| if a > 0.0 { (c / a).clamp(0.0, 1.0) } else { 0.0 };
            out.extend_from_slice(&[byte(un(p[0])), byte(un(p[1])), byte(un(p[2])), byte(a)]);
        }
        out
    }
}

/// Bilinear sample of a straight RGBA8 image at texel coordinates (clamped), premultiplied out.
fn sample(img: &Rgba, x: f32, y: f32) -> [f32; 4] {
    let x = (x - 0.5).clamp(0.0, img.w as f32 - 1.0);
    let y = (y - 0.5).clamp(0.0, img.h as f32 - 1.0);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(img.w - 1), (y0 + 1).min(img.h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let get = |xx: usize, yy: usize| {
        let p = img.px[yy * img.w + xx];
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
    };
    let (a, b, c, d) = (get(x0, y0), get(x1, y0), get(x0, y1), get(x1, y1));
    let mut out = [0.0; 4];
    for j in 0..4 {
        out[j] = (a[j] * (1.0 - fx) + b[j] * fx) * (1.0 - fy) + (c[j] * (1.0 - fx) + d[j] * fx) * fy;
    }
    out
}

/// A placed element: centre (area units, y up), size, rotation (degrees, counter-clockwise), flips.
#[derive(Clone, Copy, Debug)]
struct Place {
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    rot: f32,
    fx: f32,
    fy: f32,
}

/// Draws `img` stretched over `p` into the canvas (`res` canvas px per area unit).
fn draw_image(c: &mut Canvas, img: &Rgba, p: Place, alpha: f32, res: f32) {
    if img.w == 0 || img.h == 0 || p.w.abs() < 1e-3 || p.h.abs() < 1e-3 || alpha <= 0.0 { return; }
    let (aw, ah) = (c.w as f32 / res, c.h as f32 / res);
    let (sn, cs) = p.rot.to_radians().sin_cos();
    // Corners for the bounds.
    let mut lo = (f32::MAX, f32::MAX);
    let mut hi = (f32::MIN, f32::MIN);
    for (sx, sy) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
        let (lx, ly) = (sx * p.w * p.fx, sy * p.h * p.fy);
        let (wx, wy) = (p.cx + lx * cs - ly * sn, p.cy + lx * sn + ly * cs);
        let (px, py) = ((wx + aw / 2.0) * res, (ah / 2.0 - wy) * res);
        lo = (lo.0.min(px), lo.1.min(py));
        hi = (hi.0.max(px), hi.1.max(py));
    }
    let (x0, x1) = (lo.0.floor().max(0.0) as usize, (hi.0.ceil().max(0.0) as usize).min(c.w));
    let (y0, y1) = (lo.1.floor().max(0.0) as usize, (hi.1.ceil().max(0.0) as usize).min(c.h));
    for py in y0..y1 {
        for px in x0..x1 {
            let wx = (px as f32 + 0.5) / res - aw / 2.0 - p.cx;
            let wy = ah / 2.0 - (py as f32 + 0.5) / res - p.cy;
            // Inverse rotation, then the flips.
            let lx = (wx * cs + wy * sn) / p.fx;
            let ly = (-wx * sn + wy * cs) / p.fy;
            let (u, v) = (lx / p.w + 0.5, 0.5 - ly / p.h);
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) { continue; }
            let s = sample(img, u * img.w as f32, v * img.h as f32);
            if s[3] <= 0.0 { continue; }
            c.over(py * c.w + px, [s[0] * alpha, s[1] * alpha, s[2] * alpha, s[3] * alpha]);
        }
    }
}

// ---- Stickers (StickerArt) ----

/// StickerArt.NeedsBake.
fn needs_bake(l: &Layer) -> bool {
    l.fade > 0.0 || l.shadow || l.aspect > 0.0 || parse_color(&l.tint).is_some() || parse_color(&l.outline).is_some()
}

/// StickerArt.Over (straight alpha, as the game does it in bytes).
fn over32(d: [u8; 4], s: [u8; 4]) -> [u8; 4] {
    let sa = s[3] as f32 / 255.0;
    let da = d[3] as f32 / 255.0 * (1.0 - sa);
    let a = da + sa;
    if a <= 0.0 { return [0; 4]; }
    let m = |i: usize| ((d[i] as f32 * da + s[i] as f32 * sa) / a) as u8;
    [m(0), m(1), m(2), (a * 255.0) as u8]
}

/// StickerArt.DistanceToInside: squared distance to the nearest texel with coverage >= 0.5
/// (Felzenszwalb's two-pass transform, 1e20 for "none").
fn distance_to_inside(shape: &[f32], w: usize, h: usize) -> Vec<f32> {
    const INF: f32 = 1e20;
    let mut d: Vec<f32> = shape.iter().map(|&c| if c < 0.5 { INF } else { 0.0 }).collect();
    let n = w.max(h);
    let mut f = vec![0.0f32; n];
    let mut out = vec![0.0f32; n];
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut pass = |f: &[f32], len: usize, out: &mut [f32]| {
        let mut k = 0usize;
        v[0] = 0;
        z[0] = f32::NEG_INFINITY;
        z[1] = f32::INFINITY;
        for q in 1..len {
            loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * q as f32 - 2.0 * p as f32);
                if s <= z[k] && k > 0 { k -= 1; continue; }
                if s <= z[k] { // k == 0
                    v[0] = q;
                    z[0] = f32::NEG_INFINITY;
                    z[1] = f32::INFINITY;
                    break;
                }
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f32::INFINITY;
                break;
            }
        }
        k = 0;
        for q in 0..len {
            while z[k + 1] < q as f32 { k += 1; }
            let p = v[k];
            out[q] = ((q as f32 - p as f32).powi(2)) + f[p];
        }
    };
    for y in 0..h {
        f[..w].copy_from_slice(&d[y * w..y * w + w]);
        pass(&f[..w], w, &mut out[..w]);
        d[y * w..y * w + w].copy_from_slice(&out[..w]);
    }
    for x in 0..w {
        for y in 0..h { f[y] = d[y * w + x]; }
        pass(&f[..h], h, &mut out[..h]);
        for y in 0..h { d[y * w + x] = out[y]; }
    }
    d
}

/// RadialFade.Falloff(x, y, inner): 1 inside `inner`, 0 outside 1, smooth between.
fn falloff(x: f32, y: f32, inner: f32) -> f32 {
    let d = (x * x + y * y).sqrt();
    if d <= inner { return 1.0; }
    if d >= 1.0 { return 0.0; }
    let t = (d - inner) / (1.0 - inner);
    1.0 - (3.0 - 2.0 * t) * t * t
}

/// StickerArt.Bake: the sticker with its fade, tint, shadow and outline, and the padding it grew
/// by as a fraction of the original size (x, y).
pub fn bake(src: &Rgba, l: &Layer) -> (Rgba, (f32, f32)) {
    let (w, h) = (src.w, src.h);
    let mut px = src.px.clone();
    if l.fade > 0.0 {
        let inner = (1.0 - l.fade).clamp(0.0, 1.0);
        for y in 0..h {
            for x in 0..w {
                let u = ((x as f32 + 0.5) / w as f32) * 2.0 - 1.0;
                let v = ((y as f32 + 0.5) / h as f32) * 2.0 - 1.0;
                let f = falloff(u, v, inner);
                if f < 1.0 { let p = &mut px[y * w + x]; p[3] = (p[3] as f32 * f) as u8; }
            }
        }
    }
    if let Some(t) = parse_color(&l.tint) {
        let (th, ts, tv) = rgb_to_hsv(t.r, t.g, t.b);
        for p in px.iter_mut().filter(|p| p[3] != 0) {
            let (_, s, v) = rgb_to_hsv(p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
            let (r, g, b) = hsv_to_rgb(th, s * ts, v * tv);
            *p = [byte(r), byte(g), byte(b), p[3]];
        }
    }
    let outline = parse_color(&l.outline);
    if outline.is_none() && !l.shadow {
        return (Rgba { w, h, px }, (0.0, 0.0));
    }
    let m = w.max(h) as f32;
    let ow = if outline.is_some() { m * 0.04 } else { 0.0 };
    let drop = if l.shadow { (m * 0.035).round() } else { 0.0 };
    let pad = (drop + ow).ceil() as usize + 1;
    let (w2, h2) = (w + 2 * pad, h + 2 * pad);
    // StickerArt.ShapeOf: coverage on the padded canvas, grown by the outline width.
    let mut shape = vec![0.0f32; w2 * h2];
    for y in 0..h {
        for x in 0..w { shape[(y + pad) * w2 + x + pad] = px[y * w + x][3] as f32 / 255.0; }
    }
    if ow > 0.0 {
        let d = distance_to_inside(&shape, w2, h2);
        for (s, d) in shape.iter_mut().zip(&d) {
            let grown = (ow + 0.5 - d.sqrt()).clamp(0.0, 1.0);
            if grown > *s { *s = grown; }
        }
    }
    let mut out = vec![[0u8; 4]; w2 * h2];
    if l.shadow {
        // ShadowColour #20140F at ShadowAlpha 45 %, moved right and down by `drop`.
        let dr = drop as usize;
        for y in 0..h2 {
            for x in 0..w2 {
                if y < dr || x < dr { continue; }
                let a = shape[(y - dr) * w2 + x - dr] * 0.45;
                if a > 0.0 { out[y * w2 + x] = over32(out[y * w2 + x], [0x20, 0x14, 0x0f, (a * 255.0) as u8]); }
            }
        }
    }
    if let Some(o) = outline {
        let oc = [byte(o.r), byte(o.g), byte(o.b)];
        for (i, a) in shape.iter().enumerate() {
            if *a > 0.0 { out[i] = over32(out[i], [oc[0], oc[1], oc[2], (a * 255.0) as u8]); }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let i = (y + pad) * w2 + x + pad;
            out[i] = over32(out[i], px[y * w + x]);
        }
    }
    (Rgba { w: w2, h: h2, px: out }, (pad as f32 / w as f32, pad as f32 / h as f32))
}

// ---- Text (TMP SDF, as renderer/src/ui.rs's SDF shader draws it) ----

#[derive(Clone, Debug)]
pub struct Glyph {
    /// Atlas rect (x, y, w, h; rows top-down), bearing (x, y up), advance (font units).
    pub src: [f32; 4],
    pub bearing: (f32, f32),
    pub advance: f32,
}
/// An SDF font atlas (local_extracted/fonts/<name>: atlas.png's alpha + font.json).
pub struct CpuFont {
    pub atlas: Rgba,
    pub glyphs: HashMap<char, Glyph>,
    pub point: f32,
    pub ascent: f32,
    pub descent: f32,
    pub padding: f32,
}
impl CpuFont {
    pub fn load(dir: &Path) -> Option<CpuFont> {
        let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("font.json")).ok()?).ok()?;
        let atlas = load_png(&dir.join("atlas.png"))?;
        let mut glyphs = HashMap::new();
        for (k, g) in meta["glyphs"].as_object()? {
            let Some(c) = k.parse::<u32>().ok().and_then(char::from_u32) else { continue };
            let f = |i: usize| g[i].as_f64().unwrap_or(0.0) as f32;
            glyphs.insert(c, Glyph { src: [f(0), f(1), f(2), f(3)], bearing: (f(4), f(5)), advance: f(6) });
        }
        let f = |k: &str| meta[k].as_f64().unwrap_or(0.0) as f32;
        Some(CpuFont { atlas, glyphs, point: f("point_size").max(1.0), ascent: f("ascent"), descent: f("descent"), padding: f("padding") })
    }
}

/// The TMP material values the SDF shader reads (ui::TmpStyle's, without macroquad types).
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub face: Rgbaf,
    pub outline: Rgbaf,
    pub outline_width: f32,
    pub outline_softness: f32,
    pub face_dilate: f32,
    pub underlay: Option<(Rgbaf, (f32, f32), f32, f32)>,
    pub gradient_scale: f32,
    pub ratio_a: f32,
    pub ratio_c: f32,
    pub weight_normal: f32,
}
impl Look {
    /// From a dumped TMP material (dump_ui_prefab.py's "mat").
    pub fn from_json(m: &serde_json::Value) -> Look {
        let f = |k: &str, d: f32| m[k].as_f64().map(|x| x as f32).unwrap_or(d);
        let col = |k: &str, d: Rgbaf| m[k].as_array().map(|a| {
            let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32;
            Rgbaf { r: g(0), g: g(1), b: g(2), a: g(3) }
        }).unwrap_or(d);
        let black = Rgbaf { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        let underlay = m["keywords"].as_array().is_some_and(|k| k.iter().any(|x| x == "UNDERLAY_ON"))
            .then(|| (col("_UnderlayColor", black), (f("_UnderlayOffsetX", 0.0), f("_UnderlayOffsetY", 0.0)), f("_UnderlayDilate", 0.0), f("_UnderlaySoftness", 0.0)));
        Look {
            face: col("_FaceColor", WHITE), outline: col("_OutlineColor", black), outline_width: f("_OutlineWidth", 0.0),
            outline_softness: f("_OutlineSoftness", 0.0), face_dilate: f("_FaceDilate", 0.0), underlay, gradient_scale: f("_GradientScale", 6.0),
            ratio_a: f("_ScaleRatioA", 1.0), ratio_c: f("_ScaleRatioC", 1.0), weight_normal: f("_WeightNormal", 0.0),
        }
    }
    /// IconTextMaterial.Plain: the font's own material, an outline (0.25) in `outline` when it is a
    /// colour, the #20140F underlay (offset 0, -0.4; dilate 0.4) with `shadow`. The scale ratios
    /// are TMP's ShaderUtilities.UpdateShaderRatios (gradient scale 6, clamp 1, bold weight 0.75).
    pub fn plain(outline: &str, shadow: bool) -> Look {
        let gs = 6.0;
        let base = (gs - 1.0) / gs;
        let outline = parse_color(outline);
        let ow = if outline.is_some() { 0.25 } else { 0.0 };
        let ratio_a = base / (0.75f32 / 4.0 + ow).max(1.0);
        let ratio_c = base / (0.4f32 + 0.4).max(1.0);
        Look {
            face: WHITE, outline: outline.unwrap_or(Rgbaf { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }), outline_width: ow, outline_softness: 0.0, face_dilate: 0.0,
            underlay: shadow.then_some((Rgbaf { r: 0.125, g: 0.078, b: 0.059, a: 1.0 }, (0.0, -0.4), 0.4, 0.0)),
            gradient_scale: gs, ratio_a, ratio_c, weight_normal: 0.0,
        }
    }
}

/// One glyph quad of a laid-out line: atlas rect (with padding) and its corners in text space
/// (font units scaled to area units, y up): bottom-left, top-left, top-right, bottom-right.
struct Quad {
    src: [f32; 4],
    corners: [(f32, f32); 4],
}

/// The line's quads (centred on the origin, IconTextCurve applied) and its preferred size.
fn layout_text(font: &CpuFont, text: &str, size: f32, spacing: f32, curve: f32) -> (Vec<Quad>, (f32, f32)) {
    let k = size / font.point;
    // TMP characterSpacing is in em / 100.
    let space = spacing * 0.01 * font.point;
    let width: f32 = text.chars().filter_map(|c| font.glyphs.get(&c)).map(|g| g.advance + space).sum::<f32>() * k;
    let height = (font.ascent - font.descent) * k;
    let baseline = height / 2.0 - font.ascent * k;
    let p = font.padding;
    let mut quads = Vec::new();
    let mut pen = -width / 2.0;
    for c in text.chars() {
        let Some(g) = font.glyphs.get(&c) else { continue };
        if g.src[2] > 1.0 {
            let x0 = pen + (g.bearing.0 - p) * k;
            let top = baseline + (g.bearing.1 + p) * k;
            let (w, h) = ((g.src[2] + 2.0 * p) * k, (g.src[3] + 2.0 * p) * k);
            quads.push(Quad { src: [g.src[0] - p, g.src[1] - p, g.src[2] + 2.0 * p, g.src[3] + 2.0 * p], corners: [(x0, top - h), (x0, top), (x0 + w, top), (x0 + w, top - h)] });
        }
        pen += (g.advance + space) * k;
    }
    // IconTextCurve.WarpLine / ExtraHeight: the line on an arc of |curve| * pi radians.
    let angle = curve.abs() * std::f32::consts::PI;
    let mut extra = 0.0;
    if angle > 0.0 && !quads.is_empty() {
        let left = quads.first().map_or(0.0, |q| q.corners[0].0);
        let right = quads.last().map_or(0.0, |q| q.corners[2].0);
        let span = right - left;
        if span > 0.0 {
            let r = span / angle;
            let sign = if curve < 0.0 { -1.0 } else { 1.0 };
            extra = (1.0 - (angle * 0.5).cos()) * r;
            let cx = (right + left) * 0.5;
            for q in &mut quads {
                let mid = (q.corners[0].0 + q.corners[2].0) * 0.5;
                let theta = (mid - cx) / r;
                let (s, c) = (-sign * theta).sin_cos();
                let nx = theta.sin() * r + cx;
                let ny = (theta.cos() - 1.0) * sign * r + baseline + extra * sign * 0.5;
                for v in &mut q.corners {
                    let (dx, dy) = (v.0 - mid, v.1 - baseline);
                    *v = (nx + dx * c - dy * s, ny + dx * s + dy * c);
                }
            }
        }
    }
    (quads, (width, height + extra))
}

/// The SDF shader (ui.rs SDF_FS) for one texel: premultiplied colour.
fn sdf_shade(font: &CpuFont, look: &Look, vertex: Rgbaf, scale: f32, ax: f32, ay: f32) -> [f32; 4] {
    let sd_at = |x: f32, y: f32| {
        let s = sample(&font.atlas, x, y);
        s[3]
    };
    let weight = (look.weight_normal / 4.0 + look.face_dilate) * look.ratio_a * 0.5;
    let bias = (0.5 - weight) + 0.5 / scale;
    let outline = look.outline_width * look.ratio_a * scale;
    let softness = look.outline_softness * look.ratio_a * scale;
    let c = sd_at(ax, ay);
    let sd = (bias - c) * scale;
    let mut face = [look.face.r * vertex.r, look.face.g * vertex.g, look.face.b * vertex.b, look.face.a * vertex.a];
    let mut oc = [look.outline.r, look.outline.g, look.outline.b, look.outline.a * vertex.a];
    let face_alpha = 1.0 - ((sd - outline * 0.5 + softness * 0.5) / (1.0 + softness)).clamp(0.0, 1.0);
    let outline_alpha = (sd + outline * 0.5).clamp(0.0, 1.0) * outline.min(1.0).sqrt();
    for j in 0..3 { face[j] *= face[3]; oc[j] *= oc[3]; }
    for j in 0..4 { face[j] = (face[j] * (1.0 - outline_alpha) + oc[j] * outline_alpha) * face_alpha; }
    if let Some((ul, off, dilate, soft)) = look.underlay {
        let bscale = scale / (1.0 + soft * look.ratio_c * scale);
        let bbias = (0.5 - weight) * bscale - 0.5 - dilate * look.ratio_c * 0.5 * bscale;
        let (du, dv) = (-(off.0 * look.ratio_c) * look.gradient_scale, (off.1 * look.ratio_c) * look.gradient_scale);
        let d = sd_at(ax + du, ay + dv) * bscale;
        let u = [ul.r * ul.a * vertex.a, ul.g * ul.a * vertex.a, ul.b * ul.a * vertex.a, ul.a * vertex.a];
        let k = (d - bbias).clamp(0.0, 1.0) * (1.0 - face[3]);
        for j in 0..4 { face[j] += u[j] * k; }
    }
    face
}

fn draw_text(c: &mut Canvas, font: &CpuFont, look: &Look, vertex: Rgbaf, l: &Layer, res: f32) {
    let size = AREA_H * 0.15 * l.scale.max(0.0);
    if size <= 0.0 || l.text.trim().is_empty() { return; }
    let (quads, _) = layout_text(font, &l.text, size, l.spacing, l.curve);
    let (aw, ah) = (c.w as f32 / res, c.h as f32 / res);
    let place = element_centre(l, aw);
    let (sn, cs) = (-l.rot).to_radians().sin_cos();
    let (fx, fy) = (if l.flip_x { -1.0 } else { 1.0 }, if l.flip_y { -1.0 } else { 1.0 });
    let alpha = l.opacity.clamp(0.0, 1.0);
    let k = size / font.point;
    let scale = k * res * look.gradient_scale;
    let to_world = |x: f32, y: f32| {
        let (lx, ly) = (x * fx, y * fy);
        (place.0 + lx * cs - ly * sn, place.1 + lx * sn + ly * cs)
    };
    for q in &quads {
        // Affine map: text space -> atlas, from the quad's corners (bottom-left origin).
        let (o, tl, br) = (q.corners[0], q.corners[1], q.corners[3]);
        let ex = (br.0 - o.0, br.1 - o.1);
        let ey = (tl.0 - o.0, tl.1 - o.1);
        let det = ex.0 * ey.1 - ex.1 * ey.0;
        if det.abs() < 1e-6 { continue; }
        let mut lo = (f32::MAX, f32::MAX);
        let mut hi = (f32::MIN, f32::MIN);
        for v in q.corners {
            let (wx, wy) = to_world(v.0, v.1);
            let (px, py) = ((wx + aw / 2.0) * res, (ah / 2.0 - wy) * res);
            lo = (lo.0.min(px), lo.1.min(py));
            hi = (hi.0.max(px), hi.1.max(py));
        }
        let (x0, x1) = (lo.0.floor().max(0.0) as usize, (hi.0.ceil().max(0.0) as usize).min(c.w));
        let (y0, y1) = (lo.1.floor().max(0.0) as usize, (hi.1.ceil().max(0.0) as usize).min(c.h));
        for py in y0..y1 {
            for px in x0..x1 {
                let wx = (px as f32 + 0.5) / res - aw / 2.0 - place.0;
                let wy = ah / 2.0 - (py as f32 + 0.5) / res - place.1;
                let (tx, ty) = ((wx * cs + wy * sn) / fx, (-wx * sn + wy * cs) / fy);
                let (rx, ry) = (tx - o.0, ty - o.1);
                let a = (rx * ey.1 - ry * ey.0) / det;
                let b = (ex.0 * ry - ex.1 * rx) / det;
                if !(0.0..1.0).contains(&a) || !(0.0..1.0).contains(&b) { continue; }
                let (ax, ay) = (q.src[0] + a * q.src[2], q.src[1] + (1.0 - b) * q.src[3]);
                let s = sdf_shade(font, look, vertex, scale, ax, ay);
                if s[3] <= 0.0 { continue; }
                c.over(py * c.w + px, [s[0] * alpha, s[1] * alpha, s[2] * alpha, s[3] * alpha]);
            }
        }
    }
}

/// ModIconRenderer.PlaceElement's anchored position (area units from the middle, y up).
fn element_centre(l: &Layer, area_w: f32) -> (f32, f32) {
    ((l.x - 0.5) * area_w, (0.5 - l.y) * AREA_H)
}

// ---- Assets and the composer ----

/// What composing needs from the player's install.
pub trait Assets {
    /// A sprite by its SpriteReference string ("Atlas[Name]" or an asset GUID).
    fn sprite(&self, reference: &str) -> Option<Arc<Rgba>>;
    fn font(&self) -> Option<&CpuFont>;
    /// A text style's TMP material ("Btd6FontTitleSDF<style>").
    fn look(&self, style: &str) -> Option<Look>;
}

/// ModIconRenderer.Build into a canvas `res` px per area unit (1.0: 679 x 394).
pub fn compose(icon: &Icon, assets: &dyn Assets, res: f32) -> Canvas {
    let aw = area_w();
    let (w, h) = ((aw * res).round().max(1.0) as usize, (AREA_H * res).round().max(1.0) as usize);
    let mut c = Canvas::new(w, h);
    // Background texture, stretched (bilinear, clamped).
    let (top, bottom) = resolve_background(&icon.bg, icon.shade);
    let pattern = if PATTERNS.contains(&icon.pattern.as_str()) { icon.pattern.as_str() } else { "" };
    let (tw, th, tex) = background_texture(top, bottom, pattern);
    let bg = Rgba { w: tw, h: th, px: tex.iter().map(|p| [byte(p.r), byte(p.g), byte(p.b), byte(p.a)]).collect() };
    let full = Place { cx: 0.0, cy: 0.0, w: aw, h: AREA_H, rot: 0.0, fx: 1.0, fy: 1.0 };
    draw_image(&mut c, &bg, full, 1.0, res);
    if !icon.art.is_empty() {
        if let Some(art) = assets.sprite(&icon.art) { draw_image(&mut c, &art, full, 1.0, res); }
    }
    for l in &icon.layers {
        let alpha = l.opacity.clamp(0.0, 1.0);
        match l.kind {
            Kind::Sprite => {
                let Some(img) = assets.sprite(&l.sprite) else { continue };
                if img.w == 0 || img.h == 0 { continue; }
                let side = l.size.max(0.01) * AREA_H * l.scale.max(0.0);
                let natural = img.w as f32 / img.h as f32;
                let a = if l.aspect > 0.0 { l.aspect } else { natural }.clamp(0.1, 10.0);
                let (mut bw, mut bh) = (side, side / a);
                let baked;
                let img: &Rgba = if needs_bake(l) {
                    let (b, (gx, gy)) = bake(&img, l);
                    bw += 2.0 * bw * gx;
                    bh += 2.0 * bh * gy;
                    baked = b;
                    &baked
                } else {
                    &img
                };
                let (cx, cy) = element_centre(l, aw);
                draw_image(&mut c, img, Place { cx, cy, w: bw, h: bh, rot: -l.rot, fx: if l.flip_x { -1.0 } else { 1.0 }, fy: if l.flip_y { -1.0 } else { 1.0 } }, alpha, res);
            }
            Kind::Text => {
                let Some(font) = assets.font() else { continue };
                let (look, vertex) = match assets.look(&l.font) {
                    // A style with its own look: ModIconRenderer.TextColour is white.
                    Some(look) => (look, WHITE),
                    None => (Look::plain(&l.outline, l.shadow), parse_color(&l.color).unwrap_or(WHITE)),
                };
                draw_text(&mut c, font, &look, vertex, l, res);
            }
        }
    }
    c
}

// ---- The player's install as Assets ----

pub fn load_png(path: &Path) -> Option<Rgba> {
    let bytes = std::fs::read(path).ok()?;
    let img = macroquad::texture::Image::from_file_with_format(&bytes, Some(macroquad::prelude::ImageFormat::Png)).ok()?;
    let (w, h) = (img.width as usize, img.height as usize);
    let px = img.bytes.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect();
    Some(Rgba { w, h, px })
}

/// The exported art under local_extracted: sprite PNGs by name ("Atlas/Name" and "Name"), the
/// GUID -> name catalogue, the title font and the dumped TMP materials.
pub struct InstallAssets {
    root: PathBuf,
    index: HashMap<String, PathBuf>,
    guids: HashMap<String, String>,
    font: Option<CpuFont>,
    looks: OnceLock<HashMap<String, Look>>,
    cache: Mutex<HashMap<String, Option<Arc<Rgba>>>>,
}

impl InstallAssets {
    pub fn new(root: &Path) -> Self {
        let mut index = HashMap::new();
        // Atlas folders first ("Atlas/Name" and the plain name), then loose UI art (plain name).
        let mut atlases: Vec<_> = std::fs::read_dir(root.join("sprites")).into_iter().flatten().flatten().collect();
        atlases.sort_by_key(|e| e.file_name());
        for a in atlases {
            let atlas = a.file_name().to_string_lossy().into_owned();
            for f in std::fs::read_dir(a.path()).into_iter().flatten().flatten() {
                let name = f.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(".png") {
                    index.insert(format!("{atlas}/{stem}"), f.path());
                    index.entry(stem.to_owned()).or_insert(f.path());
                }
            }
        }
        let mut stack = vec![root.join("ui")];
        while let Some(d) = stack.pop() {
            for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = f.path();
                if p.is_dir() { if f.file_name() != "prefabs" { stack.push(p); } continue; }
                let name = f.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(".png") { index.entry(stem.to_owned()).or_insert(p); }
            }
        }
        let guids = std::fs::read(root.join("catalog_sprites.json")).ok()
            .and_then(|b| serde_json::from_slice::<HashMap<String, String>>(&b).ok()).unwrap_or_default();
        Self { root: root.to_owned(), index, guids, font: CpuFont::load(&root.join("fonts/title")), looks: OnceLock::new(), cache: Mutex::new(HashMap::new()) }
    }

    /// The PNG a SpriteReference names.
    pub fn sprite_path(&self, reference: &str) -> Option<&PathBuf> {
        let r = reference.trim();
        let (key, sub) = match r.split_once('[') {
            Some((k, rest)) => (k, rest.strip_suffix(']')),
            None => (r, None),
        };
        let guid = (key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())).then(|| key.to_ascii_lowercase());
        if let Some(sub) = sub {
            // An atlas (by address or GUID) and the sprite in it.
            let atlas = guid.as_ref().and_then(|g| self.guids.get(g)).map(|n| n.trim_end_matches(".png").to_owned()).unwrap_or_else(|| key.to_owned());
            return self.index.get(&format!("{atlas}/{sub}")).or_else(|| self.index.get(sub));
        }
        if let Some(g) = guid {
            let name = self.guids.get(&g)?;
            return self.index.get(name.trim_end_matches(".png"));
        }
        self.index.get(key)
    }

    /// TMP materials named Btd6FontTitleSDF<style> in the exported prefabs (scanned once).
    fn looks(&self) -> &HashMap<String, Look> {
        self.looks.get_or_init(|| {
            let mut out = HashMap::new();
            const NEEDLE: &str = "\"mat\":{\"name\":\"Btd6FontTitleSDF";
            for f in std::fs::read_dir(self.root.join("ui/prefabs")).into_iter().flatten().flatten() {
                let Ok(text) = std::fs::read_to_string(f.path()) else { continue };
                let mut from = 0;
                while let Some(at) = text[from..].find(NEEDLE) {
                    let start = from + at + "\"mat\":".len();
                    from = start;
                    let Some(end) = object_end(&text[start..]) else { break };
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text[start..start + end]) {
                        if let Some(style) = v["name"].as_str().and_then(|n| n.strip_prefix("Btd6FontTitleSDF")) {
                            if !style.is_empty() { out.entry(style.to_owned()).or_insert_with(|| Look::from_json(&v)); }
                        }
                    }
                }
            }
            out
        })
    }
}

/// The length of the JSON object starting at `s[0] == '{'`.
fn object_end(s: &str) -> Option<usize> {
    let (mut depth, mut in_str, mut esc) = (0i32, false, false);
    for (i, b) in s.bytes().enumerate() {
        if in_str {
            if esc { esc = false; } else if b == b'\\' { esc = true; } else if b == b'"' { in_str = false; }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => { depth -= 1; if depth == 0 { return Some(i + 1); } }
            _ => {}
        }
    }
    None
}

impl Assets for InstallAssets {
    fn sprite(&self, reference: &str) -> Option<Arc<Rgba>> {
        if let Some(hit) = self.cache.lock().ok()?.get(reference) { return hit.clone(); }
        let img = self.sprite_path(reference).and_then(|p| load_png(p)).map(Arc::new);
        if let Ok(mut c) = self.cache.lock() {
            if c.len() > 256 { c.clear(); }
            c.insert(reference.to_owned(), img.clone());
        }
        img
    }
    fn font(&self) -> Option<&CpuFont> {
        self.font.as_ref()
    }
    fn look(&self, style: &str) -> Option<Look> {
        self.looks().get(style).cloned()
    }
}

// ---- The background job: composed icons cached as PNGs ----

/// Where composed icons are kept: `<community folder>/.icons/<key>.png`.
pub fn cache_dir(root: &Path) -> PathBuf {
    crate::community_mods::folder(root).join(".icons")
}

/// Writes a canvas as PNG (tmp + rename).
pub fn write_png(c: &Canvas, path: &Path) -> Result<(), String> {
    let mut bytes = c.to_rgba8();
    // (macroquad's export_png writes rows bottom-up: hand it the flipped image.)
    let row = c.w * 4;
    for y in 0..c.h / 2 {
        let (a, b) = bytes.split_at_mut((c.h - 1 - y) * row);
        a[y * row..y * row + row].swap_with_slice(&mut b[..row]);
    }
    let img = macroquad::texture::Image { bytes, width: c.w as u16, height: c.h as u16 };
    if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let tmp = path.with_extension("tmp.png");
    img.export_png(&tmp.to_string_lossy());
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Composes icons on one background thread; `request` is cheap and callable from drawing code.
pub struct Painter {
    inner: Arc<Mutex<PainterState>>,
}
#[derive(Default)]
struct PainterState {
    queue: Vec<(String, Icon)>,
    asked: std::collections::HashSet<String>,
    ready: Vec<(String, PathBuf)>,
    running: bool,
}
impl Default for Painter {
    fn default() -> Self {
        Self { inner: Arc::new(Mutex::new(PainterState::default())) }
    }
}
/// The sprite name a composed icon is registered under.
pub fn sprite_name(key: &str) -> String {
    format!("mod-icon/{key}")
}
impl Painter {
    /// Asks for `icon` (once per key); its PNG comes back through `take_ready`.
    pub fn request(&self, root: &Path, icon: &Icon) -> String {
        let key = icon.key();
        let Ok(mut s) = self.inner.lock() else { return key };
        if !s.asked.insert(key.clone()) { return key; }
        let path = cache_dir(root).join(format!("{key}.png"));
        if path.is_file() {
            s.ready.push((key.clone(), path));
            return key;
        }
        s.queue.push((key.clone(), icon.clone()));
        if !s.running && !cfg!(test) {
            s.running = true;
            let inner = self.inner.clone();
            let root = root.to_owned();
            std::thread::spawn(move || {
                let assets = InstallAssets::new(&root);
                loop {
                    let job = { let mut s = inner.lock().unwrap(); if s.queue.is_empty() { s.running = false; None } else { Some(s.queue.remove(0)) } };
                    let Some((key, icon)) = job else { break };
                    let path = cache_dir(&root).join(format!("{key}.png"));
                    let c = compose(&icon, &assets, 1.0);
                    if write_png(&c, &path).is_ok() {
                        if let Ok(mut s) = inner.lock() { s.ready.push((key, path)); }
                    }
                }
            });
        }
        key
    }
    /// Icons composed since the last call (sprite key, PNG path).
    pub fn take_ready(&self) -> Vec<(String, PathBuf)> {
        self.inner.lock().map(|mut s| std::mem::take(&mut s.ready)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Fake {
        sprites: HashMap<String, Arc<Rgba>>,
    }
    impl Assets for Fake {
        fn sprite(&self, r: &str) -> Option<Arc<Rgba>> {
            self.sprites.get(r).cloned()
        }
        fn font(&self) -> Option<&CpuFont> {
            None
        }
        fn look(&self, _: &str) -> Option<Look> {
            None
        }
    }
    fn solid(w: usize, h: usize, c: [u8; 4]) -> Rgba {
        Rgba { w, h, px: vec![c; w * h] }
    }
    fn at(c: &Canvas, x: usize, y: usize) -> [u8; 4] {
        let p = c.px[y * c.w + x];
        let a = p[3];
        [byte(if a > 0.0 { p[0] / a } else { 0.0 }), byte(if a > 0.0 { p[1] / a } else { 0.0 }), byte(if a > 0.0 { p[2] / a } else { 0.0 }), byte(a)]
    }

    #[test]
    fn icons_parse_from_packages_and_the_compact_listing() {
        let v = json!({"bg": "g-blue", "bgShade": true, "bgPattern": "sunburst", "bgArt": "MapImages[X]", "layers": [
            {"kind": "Sprite", "x": 0.25, "y": 0.75, "scale": 0.5, "rot": -30.0, "flipX": true, "hidden": false, "sz": 0.45, "opacity": 1.0, "sprite": "Bloons[Red]", "color": "#FFFFFF"},
            {"kind": "Sprite", "hidden": true, "sprite": "Bloons[Blue]"},
            {"kind": "Text", "text": "Play!", "font": "FancyYellow", "color": "#FF5A4E", "curve": 0.2},
            {"kind": "Mystery"}]});
        let icon = Icon::parse(&v).unwrap();
        assert_eq!((icon.bg.as_str(), icon.shade, icon.pattern.as_str(), icon.art.as_str()), ("g-blue", true, "sunburst", "MapImages[X]"));
        assert_eq!(icon.layers.len(), 2);
        let s = &icon.layers[0];
        assert_eq!((s.kind, s.x, s.y, s.scale, s.rot, s.flip_x, s.flip_y, s.size), (Kind::Sprite, 0.25, 0.75, 0.5, -30.0, true, false, 0.45));
        // Compact copies drop false flags and default members: the defaults come back.
        let t = &icon.layers[1];
        assert_eq!((t.kind, t.text.as_str(), t.x, t.y, t.scale, t.opacity, t.curve), (Kind::Text, "Play!", 0.5, 0.5, 1.0, 1.0, 0.2));
        assert_eq!(icon.key(), Icon::parse(&v).unwrap().key());
        assert!(Icon::parse(&json!({"layers": []})).is_none());
        assert!(Icon::parse(&json!("x")).is_none());
    }

    #[test]
    fn backgrounds_follow_mod_icon_presets() {
        let c = |s| parse_color(s).unwrap();
        assert_eq!(area_w(), 679.0);
        // A preset's own colours when shaded; their middle when flat.
        assert_eq!(resolve_background("g-green", true), (c("#A8E05A"), c("#3F9D1D")));
        let (a, b) = resolve_background("g-green", false);
        assert_eq!(a, b);
        assert!((a.r - (0xA8 as f32 + 0x3F as f32) / 510.0).abs() < 1e-6);
        // A custom colour, shaded: Shaded(colour) (lighter top, darker bottom).
        let (top, bottom) = resolve_background("#0032FF", true);
        let (_, s, v) = rgb_to_hsv(top.r, top.g, top.b);
        assert!((s - 0.7).abs() < 1e-4 && (v - 1.0).abs() < 1e-4, "{top:?}");
        let (_, s2, v2) = rgb_to_hsv(bottom.r, bottom.g, bottom.b);
        assert!((s2 - 1.0).abs() < 1e-4 && (v2 - 0.8).abs() < 1e-4, "{bottom:?}");
        // Unknown ids fall back to the first preset.
        assert_eq!(resolve_background("nope", true), resolve_background("g-green", true));
        // The gradient runs from the top-left (top) to the bottom-right (bottom).
        let (w, h, px) = background_texture(c("#FFFFFF"), c("#000000"), "");
        assert_eq!((w, h), (64, 64));
        assert_eq!(px[0], WHITE);
        assert_eq!(px[w * h - 1].r, 0.0);
        // Patterns: 441 x 256, a share of texels lifted towards white.
        for p in ["sunburst", "stripes", "dots"] {
            let (w, h, px) = background_texture(c("#000000"), c("#000000"), p);
            assert_eq!((w, h), (441, 256));
            let lifted = px.iter().filter(|q| (q.r - 0.12).abs() < 1e-6).count();
            assert!(lifted > 0 && lifted < w * h, "{p}: {lifted}");
        }
        assert!(lifted("dots", 0.07 / ASPECT, 0.07, ASPECT));
        assert!(!lifted("dots", 0.0, 0.0, ASPECT));
    }

    #[test]
    fn layers_are_placed_sized_rotated_and_flipped_like_place_element() {
        // A 2:1 red sticker at x 0.25, y 0.25 (top-left quarter), sz 0.2, scale 1: 78.8 x 39.4 units.
        let mut sprites = HashMap::new();
        let mut half = solid(20, 10, [255, 0, 0, 255]);
        for y in 0..10 { half.px[y * 20] = [0, 0, 255, 255]; } // the left column blue
        sprites.insert("S".to_owned(), Arc::new(half));
        let assets = Fake { sprites };
        let icon = Icon::parse(&json!({"bg": "s-navy", "bgShade": false, "layers": [{"kind": "Sprite", "sprite": "S", "x": 0.25, "y": 0.25, "sz": 0.2}]})).unwrap();
        let c = compose(&icon, &assets, 1.0);
        assert_eq!((c.w, c.h), (679, 394));
        let (cx, cy) = ((0.25 * 679.0) as usize, (0.25 * 394.0) as usize);
        assert_eq!(at(&c, cx, cy), [255, 0, 0, 255]);
        // Width 78.8: inside at +38, background at +41; height 39.4: inside at +18, outside at +21.
        assert_eq!(at(&c, cx + 38, cy), [255, 0, 0, 255]);
        assert_eq!(at(&c, cx + 41, cy), [0x1B, 0x3A, 0x5E, 255]);
        assert_eq!(at(&c, cx, cy + 18), [255, 0, 0, 255]);
        assert_eq!(at(&c, cx, cy + 21), [0x1B, 0x3A, 0x5E, 255]);
        // The blue edge is on the left; flipX puts it on the right.
        assert_eq!(at(&c, cx - 38, cy)[2], 255);
        let flipped = Icon::parse(&json!({"bg": "s-navy", "bgShade": false, "layers": [{"kind": "Sprite", "sprite": "S", "x": 0.25, "y": 0.25, "sz": 0.2, "flipX": true}]})).unwrap();
        let f = compose(&flipped, &assets, 1.0);
        assert_eq!(at(&f, cx + 38, cy)[2], 255);
        assert_eq!(at(&f, cx - 38, cy), [255, 0, 0, 255]);
        // rot 90 (clockwise on screen): the 2:1 box stands upright, the blue end at the top.
        let turned = Icon::parse(&json!({"bg": "s-navy", "bgShade": false, "layers": [{"kind": "Sprite", "sprite": "S", "x": 0.25, "y": 0.25, "sz": 0.2, "rot": 90.0}]})).unwrap();
        let t = compose(&turned, &assets, 1.0);
        assert_eq!(at(&t, cx, cy + 30), [255, 0, 0, 255]);
        assert_eq!(at(&t, cx + 30, cy), [0x1B, 0x3A, 0x5E, 255]);
        assert_eq!(at(&t, cx, cy - 38)[2], 255);
        // Opacity mixes with the background; missing art leaves the layer out.
        let faint = Icon::parse(&json!({"bg": "s-navy", "bgShade": false, "layers": [{"kind": "Sprite", "sprite": "S", "x": 0.25, "y": 0.25, "sz": 0.2, "opacity": 0.5},
            {"kind": "Sprite", "sprite": "Missing", "x": 0.75, "y": 0.75}]})).unwrap();
        let fc = compose(&faint, &assets, 1.0);
        let p = at(&fc, cx, cy);
        assert!((p[0] as i32 - (255 + 0x1B) / 2).abs() <= 1, "{p:?}");
        assert_eq!(at(&fc, (0.75 * 679.0) as usize, (0.75 * 394.0) as usize), [0x1B, 0x3A, 0x5E, 255]);
    }

    #[test]
    fn stickers_bake_tint_outline_and_shadow_like_sticker_art() {
        let mut img = solid(20, 20, [0, 0, 0, 0]);
        for y in 5..15 { for x in 5..15 { img.px[y * 20 + x] = [0, 0, 200, 255]; } }
        let mut layer = Icon::parse(&json!({"layers": [{"kind": "Sprite", "sprite": "S"}]})).unwrap().layers.remove(0);
        assert!(!needs_bake(&layer));
        // Tint: hue / saturation / value from the tint, value scaled by the texel's.
        layer.tint = "#FF0000".into();
        let (t, grow) = bake(&img, &layer);
        assert_eq!(grow, (0.0, 0.0));
        assert_eq!(t.px[10 * 20 + 10], [200, 0, 0, 255]);
        assert_eq!(t.px[0], [0, 0, 0, 0]);
        // Outline: 0.04 * 20 = 0.8 texels around the shape, on a canvas padded by ceil(0.8) + 1 = 2.
        layer.tint.clear();
        layer.outline = "#FFFFFF".into();
        let (o, grow) = bake(&img, &layer);
        assert_eq!((o.w, o.h, grow), (24, 24, (0.1, 0.1)));
        assert_eq!(o.px[12 * 24 + 12], [0, 0, 200, 255]);
        let edge = o.px[12 * 24 + 6]; // one texel left of the shape
        // (StickerArt.Over truncates to bytes like the game: 255 can come out as 254.)
        assert!(edge[0] >= 254 && edge[3] == 76, "{edge:?}");
        assert_eq!(o.px[12 * 24 + 4][3], 0);
        // Shadow: drop round(0.035 * 20) = 1, #20140F at 45 % right and down of the shape.
        layer.outline.clear();
        layer.shadow = true;
        let (s, _) = bake(&img, &layer);
        assert_eq!((s.w, s.h), (24, 24));
        let below = s.px[(7 + 10) * 24 + 12]; // the row under the shape (pad 2 + 15)
        assert_eq!(below, over32([0; 4], [0x20, 0x14, 0x0f, (0.45f32 * 255.0) as u8]));
        assert!(below[0] >= 0x1f && below[3] == 114, "{below:?}");
        assert_eq!(s.px[(2 + 4) * 24 + 12][3], 0); // nothing above
        // Distances are exact Euclidean.
        let d = distance_to_inside(&[0.0, 0.0, 0.0, 1.0], 4, 1);
        assert_eq!(d, vec![9.0, 4.0, 1.0, 0.0]);
        let d = distance_to_inside(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 3, 3);
        assert_eq!(d[8], 8.0);
    }

    #[test]
    fn text_follows_the_sdf_shader_and_the_curve() {
        // A one-glyph font: a disc-shaped SDF in a 16 x 16 atlas cell.
        let mut atlas = solid(16, 16, [255, 255, 255, 0]);
        for y in 0..16 { for x in 0..16 {
            let d = (((x as f32 + 0.5 - 8.0).powi(2) + (y as f32 + 0.5 - 8.0).powi(2)).sqrt() - 5.0) / 6.0;
            atlas.px[y * 16 + x][3] = byte(0.5 - d * 0.5);
        } }
        let mut glyphs = HashMap::new();
        glyphs.insert('o', Glyph { src: [2.0, 2.0, 12.0, 12.0], bearing: (0.0, 12.0), advance: 12.0 });
        let font = CpuFont { atlas, glyphs, point: 12.0, ascent: 12.0, descent: 0.0, padding: 2.0 };
        let (quads, (w, h)) = layout_text(&font, "oo", 24.0, 0.0, 0.0);
        assert_eq!((quads.len(), w, h), (2, 48.0, 24.0));
        // Centred: the first quad starts half the width left of the middle, less the padding.
        assert_eq!(quads[0].corners[0].0, -24.0 - 4.0);
        // A curve lifts the middle relative to the ends and adds height.
        let (curved, (_, hc)) = layout_text(&font, "ooo", 24.0, 0.0, 0.5);
        assert!(hc > 24.0);
        let mid_y = |q: &Quad| (q.corners[0].1 + q.corners[2].1) / 2.0;
        assert!(mid_y(&curved[1]) > mid_y(&curved[0]) && mid_y(&curved[1]) > mid_y(&curved[2]));
        let (down, _) = layout_text(&font, "ooo", 24.0, 0.0, -0.5);
        assert!(mid_y(&down[1]) < mid_y(&down[0]));
        // Shading: solid face inside the glyph, nothing far outside; an outline colours the rim.
        let plain = Look::plain("", false);
        let inside = sdf_shade(&font, &plain, parse_color("#FF0000").unwrap(), 4.0 * 6.0, 8.0, 8.0);
        assert_eq!(inside.map(|x| (x * 100.0).round() / 100.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(sdf_shade(&font, &plain, WHITE, 24.0, 0.5, 0.5)[3], 0.0);
        let outlined = Look::plain("#00FF00", false);
        assert!((outlined.ratio_a - 5.0 / 6.0).abs() < 1e-6);
        let rim = sdf_shade(&font, &outlined, parse_color("#FF0000").unwrap(), 24.0, 8.0, 3.2);
        assert!(rim[1] > 0.0, "{rim:?}");
        let shadowed = Look::plain("", true);
        assert!(shadowed.underlay.is_some());
        let looked = Look::from_json(&json!({"name": "Btd6FontTitleSDFFancyYellow", "_FaceColor": [1.0, 0.9, 0.2, 1.0], "_OutlineWidth": 0.078, "_ScaleRatioA": 0.833, "keywords": ["OUTLINE_ON", "UNDERLAY_ON"], "_UnderlayOffsetY": -0.5}));
        assert_eq!((looked.face.g, looked.outline_width, looked.underlay.map(|u| u.1)), (0.9, 0.078, Some((0.0, -0.5))));
    }

    /// Manual check: RRBTD6_ICON_PACKAGES=<dir of CDN answers (*.b64)> RRBTD6_ICON_OUT=<dir>
    /// cargo test --bin btd6-game -- --ignored compose_cached_packages (needs local_extracted).
    #[test]
    #[ignore]
    fn compose_cached_packages() {
        let (Some(input), Some(out)) = (std::env::var_os("RRBTD6_ICON_PACKAGES"), std::env::var_os("RRBTD6_ICON_OUT")) else { return };
        let root = PathBuf::from(std::env::var_os("RRBTD6_ROOT").unwrap_or_else(|| "../local_extracted".into()));
        let assets = InstallAssets::new(&root);
        let limit: usize = std::env::var("RRBTD6_ICON_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(24);
        let mut files: Vec<_> = std::fs::read_dir(input).unwrap().flatten().map(|e| e.path()).collect();
        files.sort();
        for p in files.into_iter().take(limit) {
            let Ok(v) = crate::community_mods::decode(&std::fs::read(&p).unwrap()) else { continue };
            let Some(icon) = Icon::parse(&v["modPackage"]["manifest"]["icon"]) else { continue };
            let c = compose(&icon, &assets, 1.0);
            write_png(&c, &PathBuf::from(&out).join(format!("{}.png", p.file_stem().unwrap().to_string_lossy()))).unwrap();
        }
    }

    #[test]
    fn sprite_references_resolve_by_atlas_name_and_guid() {
        let base = std::env::temp_dir().join(format!("rrbtd6-mod-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for (dir, name) in [("sprites/Bloons", "Red"), ("sprites/UiBloonIcons", "Red"), ("ui/portraits/DartMonkey", "000-DartMonkey")] {
            std::fs::create_dir_all(base.join(dir)).unwrap();
            std::fs::write(base.join(dir).join(format!("{name}.png")), b"png").unwrap();
        }
        std::fs::write(base.join("catalog_sprites.json"), r#"{"8cac03eb4d5aa324ea7deeab89cc090e": "000-DartMonkey.png"}"#).unwrap();
        let a = InstallAssets::new(&base);
        assert!(a.sprite_path("UiBloonIcons[Red]").unwrap().ends_with("sprites/UiBloonIcons/Red.png"));
        assert!(a.sprite_path("Bloons[Red]").unwrap().ends_with("sprites/Bloons/Red.png"));
        assert!(a.sprite_path("8cac03eb4d5aa324ea7deeab89cc090e").unwrap().ends_with("000-DartMonkey.png"));
        assert!(a.sprite_path("ffffffffffffffffffffffffffffffff").is_none());
        assert!(a.sprite_path("Nope[Nothing]").is_none());
        assert_eq!(object_end(r#"{"a":{"b":"}"},"c":1} tail"#), Some(21));
        let _ = std::fs::remove_dir_all(&base);
    }
}

//! A community custom map's picture: what `MapEditorSceneController.Bake @0x180e8bc70` makes in
//! play (docs/dev/research/custom-maps-render.md). The game draws the base terrain, the areas' and
//! paths' SpriteShapes and the stamps once into a 2048 x 1267 texture (as the recording PC's game
//! did) over the terrain rectangle (384.7958 x 238.1416 world units, centred on the origin, image
//! top = world +z) and shows only that quad; props are 3D models drawn live on top (not here).
//!
//! The SpriteShape part is RustTD6's own implementation of Unity's SpriteShape for the options the
//! maps use (closed areas with fill + edges, open paths with edges; splineDetail 16, adaptive UV,
//! one edge sprite per shape), checked against the game's own bakes (SimRecorder
//! CustomMap_<CODE>_bake.png: mean difference 1.8-3.9 / 255 on 5 maps, 2026-12-09). Measured there:
//! fills at 20 texels per unit (FILL_PPU), area edges with the sprite's top outside the shape.
//! STAND-IN: corner sprites, sprite borders and fillOffset are not drawn; edges are centred by the
//! sprite pivot and tiled a whole number of times per closed / open run (path edges: right side,
//! slightly different tiling phase in ZFMCVXR / ZFUYDAD).
//!
//! The result is written as a map model (`models/map_custommap-<code>/`: one quad, `bake.png`) so
//! the ordinary map path (mod_maps::model_dir, render3d::Model::load) draws it, plus a smaller
//! copy as `maps/<key>/terrain.png` for the 2D view.
use crate::custom_maps::{CustomMap, PathNode};
use image::{Rgba, RgbaImage};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Bump when the picture's rules change (a cached bake older than this is made again).
const BAKE_VERSION: u32 = 3;
/// StandardTerrain's mesh (HalfSizeTerrain): x +-192.397888, z +-119.070801.
const HALF_W: f32 = 192.397888;
const HALF_H: f32 = 119.070801;
/// Bake @0x180e8bc70: width 4096, or 2048 when DeviceScaleCheck.DeviceScale != 0; height
/// (int)(width / aspect). The game's own bakes on the recording PC are 2048 x 1267
/// (SimRecorder CustomMap_<CODE>_bake.png).
const W: u32 = 2048;
const H: u32 = 1267;
/// The terrain mesh's UVs (slightly inset): x -192.4 -> 0.00222325, +192.4 -> 0.9949044;
/// z -119.07 -> 0.00118302, +119.07 -> 0.99603623.
const U0: f32 = 0.00222325;
const U1: f32 = 0.9949044;
const V0: f32 = 0.00118302;
const V1: f32 = 0.99603623;
/// A sprite's pixels per unit when sprites.json lacks it (the map editor sprites' 10.8).
const SPRITE_PPU: f32 = 10.8;
/// The fill textures' scale: 20 texels per world unit, v up along spline-local y (MEASURED: the
/// game's bakes, SimRecorder CustomMap_<CODE>_bake.png, WaterTile1 512 px repeats every 25.6
/// units, correlation peak at 20.0; the prefab's m_FillPixelPerUnit 10.8 would be 47.4).
const FILL_PPU: f32 = 20.0;
/// SpriteShapeController.m_SplineDetail.
const DETAIL: usize = 16;

/// A sprite from map_editor/textures (sprites.json: rect, pivot, ppu, border).
struct Sprite {
    img: RgbaImage,
    pivot: [f32; 2],
    ppu: f32,
}

struct Assets {
    dir: PathBuf,
    meta: Value,
    cache: HashMap<String, Option<std::rc::Rc<Sprite>>>,
}

impl Assets {
    fn sprite(&mut self, png: &str) -> Option<std::rc::Rc<Sprite>> {
        if let Some(s) = self.cache.get(png) {
            return s.clone();
        }
        let s = image::open(self.dir.join("textures").join(png)).ok().map(|i| {
            let m = &self.meta[png];
            let f = |v: &Value, d: f32| v.as_f64().map_or(d, |x| x as f32);
            std::rc::Rc::new(Sprite {
                img: i.to_rgba8(),
                pivot: [f(&m["pivot"][0], 0.5), f(&m["pivot"][1], 0.5)],
                ppu: f(&m["ppu"], SPRITE_PPU),
            })
        });
        self.cache.insert(png.to_string(), s.clone());
        s
    }
}

/// Bilinear sample at uv (0..1, v up as Unity's: v 0 is the image's bottom row), wrap Repeat or Clamp.
fn sample(img: &RgbaImage, u: f32, v: f32, repeat: bool) -> [f32; 4] {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let x = u * w as f32 - 0.5;
    let y = (1.0 - v) * h as f32 - 0.5;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |xi: i64, yi: i64| -> [f32; 4] {
        let (xi, yi) = if repeat { (xi.rem_euclid(w), yi.rem_euclid(h)) } else { (xi.clamp(0, w - 1), yi.clamp(0, h - 1)) };
        let p = img.get_pixel(xi as u32, yi as u32).0;
        [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]
    };
    let (a, b, c, d) = (at(x0 as i64, y0 as i64), at(x0 as i64 + 1, y0 as i64), at(x0 as i64, y0 as i64 + 1), at(x0 as i64 + 1, y0 as i64 + 1));
    let mut o = [0.0; 4];
    for k in 0..4 {
        o[k] = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
    }
    o
}

/// The bake target, premultiplied RGBA (Sprites/Default: One, OneMinusSrcAlpha).
struct Canvas {
    px: Vec<[f32; 4]>,
}

impl Canvas {
    /// Spline-local (x, y) (= sim) -> pixel (column, row from the top): world (x, -y), image top +z.
    fn to_px(p: [f32; 2]) -> [f32; 2] {
        [(p[0] + HALF_W) / (2.0 * HALF_W) * W as f32, (HALF_H + p[1]) / (2.0 * HALF_H) * H as f32]
    }
    fn from_px(x: f32, y: f32) -> [f32; 2] {
        [x / W as f32 * 2.0 * HALF_W - HALF_W, y / H as f32 * 2.0 * HALF_H - HALF_H]
    }
    fn blend(&mut self, i: usize, c: [f32; 4]) {
        let d = &mut self.px[i];
        let a = c[3];
        for k in 0..3 {
            d[k] = c[k] * a + d[k] * (1.0 - a);
        }
        d[3] = a + d[3] * (1.0 - a);
    }
    /// A polygon filled even-odd (pixel centres), each covered pixel's colour from its local point.
    fn fill(&mut self, poly: &[[f32; 2]], mut colour: impl FnMut([f32; 2]) -> [f32; 4]) {
        if poly.len() < 3 {
            return;
        }
        let pts: Vec<[f32; 2]> = poly.iter().map(|&p| Self::to_px(p)).collect();
        let (lo, hi) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
        let (r0, r1) = ((lo - 0.5).ceil().max(0.0) as i64, ((hi - 0.5).floor() as i64).min(H as i64 - 1));
        let mut xs = Vec::new();
        for r in r0..=r1 {
            let y = r as f32 + 0.5;
            xs.clear();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a[1] <= y) != (b[1] <= y) {
                    xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                }
            }
            xs.sort_by(f32::total_cmp);
            for pair in xs.chunks(2) {
                if pair.len() < 2 {
                    break;
                }
                let (c0, c1) = ((pair[0] - 0.5).ceil().max(0.0) as i64, ((pair[1] - 0.5).floor() as i64).min(W as i64 - 1));
                for c in c0..=c1 {
                    let p = Self::from_px(c as f32 + 0.5, y);
                    let col = colour(p);
                    self.blend(r as usize * W as usize + c as usize, col);
                }
            }
        }
    }
    /// A triangle with per-vertex uv (affine: the bake camera is orthographic).
    fn tri(&mut self, p: [[f32; 2]; 3], uv: [[f32; 2]; 3], img: &RgbaImage, repeat: bool) {
        let q = p.map(Self::to_px);
        let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
        if area.abs() < 1e-9 {
            return;
        }
        let (x0, x1) = (q.iter().map(|v| v[0]).fold(f32::MAX, f32::min), q.iter().map(|v| v[0]).fold(f32::MIN, f32::max));
        let (y0, y1) = (q.iter().map(|v| v[1]).fold(f32::MAX, f32::min), q.iter().map(|v| v[1]).fold(f32::MIN, f32::max));
        let (c0, c1) = ((x0 - 0.5).ceil().max(0.0) as i64, ((x1 - 0.5).floor() as i64).min(W as i64 - 1));
        let (r0, r1) = ((y0 - 0.5).ceil().max(0.0) as i64, ((y1 - 0.5).floor() as i64).min(H as i64 - 1));
        for r in r0..=r1 {
            for c in c0..=c1 {
                let (x, y) = (c as f32 + 0.5, r as f32 + 0.5);
                let w0 = ((q[1][0] - x) * (q[2][1] - y) - (q[2][0] - x) * (q[1][1] - y)) / area;
                let w1 = ((q[2][0] - x) * (q[0][1] - y) - (q[0][0] - x) * (q[2][1] - y)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let u = w0 * uv[0][0] + w1 * uv[1][0] + w2 * uv[2][0];
                let v = w0 * uv[0][1] + w1 * uv[1][1] + w2 * uv[2][1];
                let col = sample(img, u, v, repeat);
                self.blend(r as usize * W as usize + c as usize, col);
            }
        }
    }
}

/// A document Vector3: "x,y,z" or {x, y, z}.
fn vec3_of(v: &Value) -> [f32; 3] {
    match v {
        Value::String(t) => {
            let f: Vec<f32> = t.split(',').map(|x| x.trim().parse().unwrap_or(0.0)).collect();
            [0, 1, 2].map(|i| f.get(i).copied().unwrap_or(0.0))
        }
        _ => ["x", "y", "z"].map(|c| v[c].as_f64().unwrap_or(0.0) as f32),
    }
}

fn node_xy(n: &PathNode) -> [f32; 2] {
    [n.position[0], n.position[1]]
}

/// The spline's points: each segment a cubic Bezier (node, node + rightTangent, next + leftTangent,
/// next) at DETAIL steps; Linear tangent mode (sharp area corners) has no tangents.
fn contour(nodes: &[PathNode], closed: bool, linear: bool) -> Vec<[f32; 2]> {
    let n = nodes.len();
    let segs = if closed { n } else { n.saturating_sub(1) };
    let mut out = Vec::new();
    for s in 0..segs {
        let (a, b) = (&nodes[s], &nodes[(s + 1) % n]);
        let p0 = node_xy(a);
        let p3 = node_xy(b);
        let (p1, p2) = if linear {
            (p0, p3)
        } else {
            ([p0[0] + a.right_tangent[0], p0[1] + a.right_tangent[1]], [p3[0] + b.left_tangent[0], p3[1] + b.left_tangent[1]])
        };
        for k in 0..DETAIL {
            let t = k as f32 / DETAIL as f32;
            let m = 1.0 - t;
            let f = |i: usize| m * m * m * p0[i] + 3.0 * m * m * t * p1[i] + 3.0 * m * t * t * p2[i] + t * t * t * p3[i];
            out.push([f(0), f(1)]);
        }
    }
    if !closed {
        if let Some(l) = nodes.last() {
            out.push(node_xy(l));
        }
    }
    out
}

/// The edge sprite laid along `pts` (an open run; `closed` adds the closing segment), tiled a whole
/// number of times over the run's length (adaptive UV), its height `height` x the sprite's,
/// the sprite's pivot on the line and its top on the `outward` side.
fn edge(cv: &mut Canvas, pts: &[[f32; 2]], closed: bool, sprite: &Sprite, height: f32, outward: f32) {
    let mut run: Vec<[f32; 2]> = pts.to_vec();
    if closed && !pts.is_empty() {
        run.push(pts[0]);
    }
    if run.len() < 2 || height <= 0.0 {
        return;
    }
    let len: Vec<f32> = std::iter::once(0.0)
        .chain(run.windows(2).scan(0.0, |acc, w| {
            *acc += ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
            Some(*acc)
        }))
        .collect();
    let total = *len.last().unwrap();
    if total <= 0.0 {
        return;
    }
    let sw = sprite.img.width() as f32 / sprite.ppu;
    let sh = sprite.img.height() as f32 / sprite.ppu * height;
    let tiles = (total / sw).round().max(1.0);
    let (below, above) = (sprite.pivot[1] * sh, (1.0 - sprite.pivot[1]) * sh);
    // Each point's normal: the average of its segments' (a miter of the run).
    let seg_n: Vec<[f32; 2]> = run.windows(2).map(|w| {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-6);
        [-dy / l * outward, dx / l * outward]
    }).collect();
    let normal = |i: usize| -> [f32; 2] {
        let a = if i > 0 { seg_n[i - 1] } else if closed { seg_n[seg_n.len() - 1] } else { seg_n[0] };
        let b = if i < seg_n.len() { seg_n[i] } else if closed { seg_n[0] } else { seg_n[seg_n.len() - 1] };
        let m = [a[0] + b[0], a[1] + b[1]];
        let l = (m[0] * m[0] + m[1] * m[1]).sqrt();
        if l < 1e-4 { a } else { [m[0] / l, m[1] / l] }
    };
    for i in 0..run.len() - 1 {
        let (na, nb) = (normal(i), normal(i + 1));
        let (a, b) = (run[i], run[i + 1]);
        let (ua, ub) = (len[i] / total * tiles, len[i + 1] / total * tiles);
        // Split at tile boundaries so each piece's u stays in one tile (wrap Clamp sprites).
        let mut cuts = vec![ua];
        let mut k = ua.floor() + 1.0;
        while k < ub {
            cuts.push(k);
            k += 1.0;
        }
        cuts.push(ub);
        for w in cuts.windows(2) {
            let (t0, t1) = ((w[0] - ua) / (ub - ua).max(1e-9), (w[1] - ua) / (ub - ua).max(1e-9));
            let lerp = |p: [f32; 2], q: [f32; 2], t: f32| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
            let (p0, p1) = (lerp(a, b, t0), lerp(a, b, t1));
            let (n0, n1) = (lerp(na, nb, t0), lerp(na, nb, t1));
            let base = w[0].floor();
            let (u0, u1) = (w[0] - base, w[1] - base);
            let lo0 = [p0[0] - n0[0] * below, p0[1] - n0[1] * below];
            let hi0 = [p0[0] + n0[0] * above, p0[1] + n0[1] * above];
            let lo1 = [p1[0] - n1[0] * below, p1[1] - n1[1] * below];
            let hi1 = [p1[0] + n1[0] * above, p1[1] + n1[1] * above];
            cv.tri([lo0, hi0, hi1], [[u0, 0.0], [u0, 1.0], [u1, 1.0]], &sprite.img, false);
            cv.tri([lo0, hi1, lo1], [[u0, 0.0], [u1, 1.0], [u1, 0.0]], &sprite.img, false);
        }
    }
}

/// Twice the signed area (positive: counter-clockwise in spline-local x right / y up).
fn signed_area(p: &[[f32; 2]]) -> f32 {
    (0..p.len()).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        a[0] * b[1] - b[0] * a[1]
    }).sum()
}

/// MapEditorPath.SetSplineWidth @0x180e8a2a0: the points' height by pathWidth.
fn path_height(w: i32) -> f32 {
    match w {
        0 => 0.0,
        1 => 0.75,
        2 => 1.0,
        3 => 1.25,
        _ => 2.0,
    }
}

enum Item<'a> {
    Area(&'a crate::custom_maps::AreaData),
    Path(&'a crate::custom_maps::PathData),
    Stamp(&'a Value),
}

/// The baked picture of `map`, or None when the editor textures aren't extracted.
pub fn bake(root: &Path, map: &CustomMap, doc: &Value) -> Option<RgbaImage> {
    let dir = root.join("map_editor");
    let editor: Value = serde_json::from_slice(&std::fs::read(dir.join("map_editor.json")).ok()?).ok()?;
    let meta: Value = serde_json::from_slice(&std::fs::read(dir.join("textures").join("sprites.json")).ok()?).ok()?;
    let mut assets = Assets { dir, meta, cache: HashMap::new() };
    let by_id = |list: &str, id: i64| editor[list].as_array().and_then(|a| a.iter().find(|e| e["id"].as_i64() == Some(id))).cloned();
    let mut cv = Canvas { px: vec![[0.0; 4]; (W * H) as usize] };
    // 1. The terrain (queue 1987, drawn before the sprites): its _MainTex over the quad's UVs.
    if let Some(png) = by_id("terrains", map.base_texture as i64).and_then(|t| t["textures"]["_MainTex"]["png"].as_str().map(str::to_string)) {
        if let Ok(t) = image::open(assets.dir.join("textures").join(&png)) {
            let t = t.to_rgba8();
            for r in 0..H {
                let v = V1 + (V0 - V1) * (r as f32 + 0.5) / H as f32;
                for c in 0..W {
                    let u = U0 + (U1 - U0) * (c as f32 + 0.5) / W as f32;
                    let s = sample(&t, u, v, true);
                    cv.blend((r * W + c) as usize, [s[0], s[1], s[2], 1.0]);
                }
            }
        }
    }
    // 2. Areas, paths, stamps: sortingOrder = orderInLayer; equal orders by distance to the
    // camera (stamps at 0.2 are nearer than the shapes at 0.01, so drawn later), then document order.
    let mut items: Vec<(i32, u8, usize, Item)> = Vec::new();
    // In play only items that aren't hidden are drawn (<DrawPathAndAreaTasks>d__13 @0x180e7c940:
    // Where(CustomMapManagers.IsNotHidden @0x180e4af30)): MapEditorAreaData.get_IsHidden
    // @0x1814a77c0 = areaType 3 or 5; MapEditorPathData.get_IsHidden @0x1814a7ed0 = textureId 70014.
    for (i, a) in map.areas.iter().enumerate().filter(|(_, a)| !matches!(a.area.area_type, 3 | 5)) {
        items.push((a.order_in_layer, 0, i, Item::Area(a)));
    }
    for (i, p) in map.paths.iter().enumerate().filter(|(_, p)| p.texture_id != 70014) {
        items.push((p.order_in_layer, 0, 10_000 + i, Item::Path(p)));
    }
    if let Some(stamps) = doc["customMapModel"]["StampData"].as_array() {
        for (i, s) in stamps.iter().enumerate() {
            items.push((s["orderInLayer"].as_i64().unwrap_or(0) as i32, 1, i, Item::Stamp(s)));
        }
    }
    items.sort_by_key(|i| (i.0, i.1, i.2));
    for (_, _, _, item) in items {
        match item {
            Item::Area(a) => {
                let Some(shape) = by_id("areas", a.texture_id as i64) else { continue };
                let pts = contour(&a.nodes, true, a.sharp_corners);
                if pts.len() < 3 {
                    continue;
                }
                if let Some(fill) = shape["fill_png"].as_str().and_then(|f| assets.sprite(f)) {
                    let (tw, th) = (fill.img.width() as f32 / FILL_PPU, fill.img.height() as f32 / FILL_PPU);
                    cv.fill(&pts, |p| sample(&fill.img, p[0] / tw, p[1] / th, true));
                }
                let outward = if signed_area(&pts) > 0.0 { 1.0 } else { -1.0 };
                if let Some(e) = shape["angles"][0]["sprites"][0].as_str().and_then(|f| assets.sprite(f)) {
                    edge(&mut cv, &pts, true, &e, 1.0, outward);
                }
            }
            Item::Path(p) => {
                let Some(shape) = by_id("tracks", p.texture_id as i64) else { continue };
                // Nodes up to the first exit node (ConnectExitNodeToSpline: OPEN).
                let end = p.nodes.iter().position(|n| n.is_exit_node).map_or(p.nodes.len(), |k| k + 1);
                let pts = contour(&p.nodes[..end], false, false);
                if let Some(e) = shape["angles"][0]["sprites"][0].as_str().and_then(|f| assets.sprite(f)) {
                    edge(&mut cv, &pts, false, &e, path_height(p.path_width), 1.0);
                }
            }
            Item::Stamp(s) => {
                let Some(png) = s["id"].as_i64().and_then(|id| by_id("stamps", id)).and_then(|t| t["png"].as_str().map(str::to_string)) else { continue };
                let Some(sp) = assets.sprite(&png) else { continue };
                let (pos, rot) = (vec3_of(&s["positionalData"]["position"]), vec3_of(&s["positionalData"]["rotation"]));
                // StampDisplay.LoadData: local (pos.x, 0.1, -pos.y), Euler(90, rot.y, rot.z), scale 1.
                // Seen from above (image right +x, up +z): rot.z turns it counter-clockwise, rot.y clockwise.
                let ang = (rot[2] - rot[1]).to_radians();
                let (sn, cs) = ang.sin_cos();
                let (w, h) = (sp.img.width() as f32 / sp.ppu, sp.img.height() as f32 / sp.ppu);
                // Sprite (x right, y up) -> world (x, z up) -> spline-local (x, -z).
                let corner = |fx: f32, fy: f32| -> [f32; 2] {
                    let (x, y) = ((fx - sp.pivot[0]) * w, (fy - sp.pivot[1]) * h);
                    let (wx, wz) = (x * cs - y * sn, x * sn + y * cs);
                    [pos[0] + wx, pos[1] - wz]
                };
                let q = [corner(0.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0), corner(1.0, 0.0)];
                cv.tri([q[0], q[1], q[2]], [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0]], &sp.img, false);
                cv.tri([q[0], q[2], q[3]], [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0]], &sp.img, false);
            }
        }
    }
    let mut out = RgbaImage::new(W, H);
    for (i, p) in cv.px.iter().enumerate() {
        let a = p[3];
        // Shown with the terrain shader over nothing: straight colour, opaque where drawn.
        let c = |k: usize| (if a > 0.0 { p[k] / a.max(1e-6) * a.min(1.0) + (1.0 - a) * 0.0 } else { 0.0 }.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.put_pixel(i as u32 % W, i as u32 / W, Rgba([c(0), c(1), c(2), (a.clamp(0.0, 1.0) * 255.0).round() as u8]));
    }
    Some(out)
}

/// The baked picture's quad (x, file z, u, v); see ensure_model.
const QUAD: [(f32, f32, f32, f32); 4] = [(-HALF_W, HALF_H, 0.0, 1.0), (-HALF_W, -HALF_H, 0.0, 0.0), (HALF_W, HALF_H, 1.0, 1.0), (HALF_W, -HALF_H, 1.0, 0.0)];

/// The map model directory for map `key` (`custommap-<code>`): baked (once per document and
/// BAKE_VERSION) when missing or stale. Errors are printed; the caller loads whatever is there.
pub fn ensure_model(root: &Path, key: &str, code: &str) {
    let dir = root.join("models").join(format!("map_{key}"));
    let doc_path = crate::custom_maps::folder(root).join(format!("{code}.json"));
    let Ok(body) = std::fs::read(&doc_path) else { return };
    let stamp = format!("{BAKE_VERSION} {} {}", body.len(), {
        let mut h: u64 = 1469598103934665603;
        for b in &body {
            h = (h ^ *b as u64).wrapping_mul(1099511628211);
        }
        h
    });
    if std::fs::read_to_string(dir.join("source.txt")).is_ok_and(|s| s == stamp) && dir.join("meta.json").is_file() {
        return;
    }
    let result = (|| -> Result<(), String> {
        let doc = crate::custom_maps::parse_document(&body)?;
        let map: CustomMap = serde_json::from_value(doc["customMapModel"].clone()).map_err(|e| e.to_string())?;
        let img = bake(root, &map, &doc).ok_or("the map editor textures aren't extracted")?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        img.save(dir.join("bake.png")).map_err(|e| e.to_string())?;
        // One quad over the terrain rectangle at y 0. Model files are Unity world (file z = world z
        // = our map frame's y = -sim y, as the towers are drawn; render3d::gl turns it for GL), and
        // UVs Unity's (v up), as CreateQuad @0x180e8c470: the image's top (world +z, sim -y) is v 1.
        let mut verts = Vec::new();
        for (x, z, u, v) in QUAD {
            for f in [x, 0.0, z, u, v] {
                verts.extend_from_slice(&f.to_le_bytes());
            }
        }
        let idx: Vec<u8> = [0u32, 1, 2, 2, 1, 3, 0, 2, 1, 2, 3, 1].iter().flat_map(|i| i.to_le_bytes()).collect();
        std::fs::write(dir.join("verts.bin"), verts).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("idx.bin"), idx).map_err(|e| e.to_string())?;
        let meta = json!({"parts": [{"name": "CustomMapBake", "material": "CustomMapBake", "texture": "bake.png",
            "tint": [[1, 1, 1, 1]], "cull": 0, "vcount": 4, "icount": 12, "voff": 0, "ioff": 0}]});
        std::fs::write(dir.join("meta.json"), serde_json::to_string_pretty(&meta).unwrap()).map_err(|e| e.to_string())?;
        // The 2D view's picture (mod_maps::terrain_file): a quarter-size copy.
        let small = image::imageops::resize(&img, W / 4, H / 4, image::imageops::FilterType::Triangle);
        let tdir = root.join("maps").join(key);
        std::fs::create_dir_all(&tdir).map_err(|e| e.to_string())?;
        small.save(tdir.join("terrain.png")).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("source.txt"), &stamp).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = result {
        eprintln!("custom map {code}: picture not made: {e}");
    }
}

/// One prop as AnimModel draws it: `tilt` (pitch, roll, scale) then yaw, at `pos` (model file frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropPose {
    pub pos: [f32; 3],
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    pub scale: f32,
}

/// PropManager.CreatePropFromCustomModelData @0x18127eeb0 / PropBase.SetTransform @0x18127c930 /
/// SetRotation @0x18127c0a0: world position (x, heightOffset, z) (HYPOTHESIS: heightOffset is the
/// display height, research §5), Quaternion.Euler(x, y, z) = Ry * Rx * Rz, uniform scale. Model
/// files and AnimModel positions are that Unity world as is (file z = world z, our map frame's y,
/// as the towers are drawn; render3d::gl turns it for GL), and AnimModel turns by Ry(yaw)
/// Rx(-pitch) Rz(roll): yaw = y, pitch = -x, roll = z.
pub fn prop_pose(position: [f32; 3], rotation: [f32; 3], scale: f32, height_offset: f32) -> PropPose {
    PropPose {
        pos: [position[0], height_offset, position[2]],
        pitch: -rotation[0].to_radians(),
        roll: rotation[2].to_radians(),
        yaw: rotation[1].to_radians(),
        scale,
    }
}

/// A custom map's props (models/map_editor/<name>), drawn live over the baked quad.
/// STAND-IN: each is shown in its idle clip's first frame (PropIdleAnimation; the clip the game's
/// Animator rests in is not read yet), without its ground shadow; ambient-effect props
/// (propSetType 3) and props removed in play are not handled.
pub struct Props {
    models: Vec<Option<crate::anim::AnimModel>>,
    items: Vec<(usize, PropPose)>,
}

impl Props {
    pub async fn load(root: &Path, code: &str) -> Option<Props> {
        let body = std::fs::read(crate::custom_maps::folder(root).join(format!("{code}.json"))).ok()?;
        let doc = crate::custom_maps::parse_document(&body).ok()?;
        let editor: Value = serde_json::from_slice(&std::fs::read(root.join("map_editor").join("map_editor.json")).ok()?).ok()?;
        let names: HashMap<i64, (String, i64)> = editor["props"].as_array()?.iter()
            .filter_map(|p| Some((p["id"].as_i64()?, (p["name"].as_str()?.trim().to_string(), p["propSetType"].as_i64().unwrap_or(0)))))
            .collect();
        let mut index: HashMap<String, usize> = HashMap::new();
        let mut models = Vec::new();
        let mut items = Vec::new();
        for p in doc["customMapModel"]["PropData"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let Some((name, kind)) = p["id"].as_i64().and_then(|id| names.get(&id)) else { continue };
            if *kind == 3 {
                continue;
            }
            let k = match index.get(name) {
                Some(&k) => k,
                None => {
                    models.push(crate::anim::AnimModel::load(&root.join("models").join("map_editor").join(name)).await);
                    index.insert(name.clone(), models.len() - 1);
                    models.len() - 1
                }
            };
            let pd = &p["positionalData"];
            let f = |v: &Value, d: f32| v.as_f64().map_or(d, |x| x as f32);
            items.push((k, prop_pose(vec3_of(&pd["position"]), vec3_of(&pd["rotation"]), f(&pd["scale"], 1.0), f(&pd["heightOffset"], 0.0))));
        }
        Some(Props { models, items })
    }

    pub fn draw(&mut self, shaders: &crate::anim::Shaders, outline_scale: f32) {
        let (mut bodies, mut outlines) = (Vec::new(), Vec::new());
        for &(k, pose) in &self.items {
            let Some(m) = self.models[k].as_mut() else { continue };
            let clip = m.clip_named("PropIdleAnimation").unwrap_or_else(|| m.idle_clip());
            m.tilt = Some((pose.pitch, pose.roll, pose.scale));
            let (b, o) = m.meshes(clip, 0.0, pose.pos, pose.yaw, outline_scale, false, None);
            m.tilt = None;
            bodies.push(b);
            outlines.push(o);
        }
        let b: Vec<&[crate::anim::PosedMesh]> = bodies.iter().map(Vec::as_slice).collect();
        let o: Vec<&[crate::anim::PosedMesh]> = outlines.iter().map(Vec::as_slice).collect();
        crate::anim::draw_meshes(shaders, &o, &b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_frame_round_trips() {
        let p = [12.5, -40.25];
        let q = Canvas::to_px(p);
        let r = Canvas::from_px(q[0], q[1]);
        assert!((r[0] - p[0]).abs() < 1e-3 && (r[1] - p[1]).abs() < 1e-3);
        // Spline-local y -119.07 (world +z) is the image's top row.
        assert!(Canvas::to_px([0.0, -HALF_H])[1].abs() < 1e-3);
    }

    /// prop_pose through AnimModel's turn (scale, Rz(roll), Rx(-pitch), Ry(yaw); anim.rs
    /// meshes_inner) equals Unity's Quaternion.Euler(x, y, z) * v in the world (file frame = Unity's).
    #[test]
    fn prop_pose_matches_unity_euler() {
        let (rx, ry, rz) = (68f32, -5f32, 44f32);
        let v = [1.0f32, 2.0, 3.0]; // a vertex in the model file (= Unity local)
        let s = 1.03;
        // Unity: world = R * s * local, local = v.
        let rot = |a: f32, axis: usize, p: [f32; 3]| -> [f32; 3] {
            let (sn, c) = a.to_radians().sin_cos();
            match axis {
                0 => [p[0], p[1] * c - p[2] * sn, p[1] * sn + p[2] * c],
                1 => [p[0] * c + p[2] * sn, p[1], -p[0] * sn + p[2] * c],
                _ => [p[0] * c - p[1] * sn, p[0] * sn + p[1] * c, p[2]],
            }
        };
        let local = [v[0] * s, v[1] * s, v[2] * s];
        let w = rot(ry, 1, rot(rx, 0, rot(rz, 2, local)));
        let want = w;
        // AnimModel.
        let p = prop_pose([0.0; 3], [rx, ry, rz], s, 0.0);
        let (sp, cp) = p.pitch.sin_cos();
        let (sr, cr) = p.roll.sin_cos();
        let [x, y, z] = v.map(|c| c * p.scale);
        let (x, y) = (x * cr - y * sr, y * cr + x * sr);
        let (y, z) = (y * cp + z * sp, z * cp - y * sp);
        let (sy, cy) = p.yaw.sin_cos();
        let got = [x * cy + z * sy, y, -x * sy + z * cy];
        for i in 0..3 {
            assert!((got[i] - want[i]).abs() < 1e-4, "{got:?} vs {want:?}");
        }
    }

    /// The bake's top row (Canvas row 0, spline y -HALF_H = world +z) lands at file z +HALF_H, where
    /// towers at map-frame y +HALF_H (sim y -HALF_H) stand: Unity v 1 there (the loader reads 1 - v).
    #[test]
    fn quad_puts_image_top_at_world_plus_z() {
        for (_, z, _, v) in QUAD {
            assert_eq!(v, if z > 0.0 { 1.0 } else { 0.0 });
        }
        let p = prop_pose([3.0, 0.0, -40.0], [0.0; 3], 1.0, 0.5);
        assert_eq!(p.pos, [3.0, 0.5, -40.0]);
    }

    #[test]
    fn path_heights() {
        assert_eq!([0, 1, 2, 3, 7].map(path_height), [0.0, 0.75, 1.0, 1.25, 2.0]);
    }

    /// Bakes RRBTD6_CUSTOM_MAP_DOC with RRBTD6_CUSTOM_MAP_ROOT's map_editor into RRBTD6_CUSTOM_MAP_BAKE.
    #[test]
    fn real_document_bakes() {
        let (Some(doc), Some(out)) = (std::env::var_os("RRBTD6_CUSTOM_MAP_DOC"), std::env::var_os("RRBTD6_CUSTOM_MAP_BAKE")) else { return };
        let root = std::env::var_os("RRBTD6_CUSTOM_MAP_ROOT").map(PathBuf::from).unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted").into());
        let v = crate::custom_maps::parse_document(&std::fs::read(doc).unwrap()).unwrap();
        let map: CustomMap = serde_json::from_value(v["customMapModel"].clone()).unwrap();
        let t = std::time::Instant::now();
        let img = bake(&root, &map, &v).expect("map editor textures");
        eprintln!("baked in {:?}", t.elapsed());
        img.save(out).unwrap();
    }
}

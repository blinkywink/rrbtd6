//! 3D view: BTD6's in-game camera is orthographic, pitched 60 degrees
//! (ui_scenes "Scene" camera: rotation x=0.5 w=0.866, orthographic size
//! 100.459). Models are exported by tools/assets/export_model.py in Unity
//! world space (left-handed, y up); we draw in GL space with z negated.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams};
use macroquad::models::Vertex;
use macroquad::prelude::*;
use std::path::Path;

/// Indices cap each batch at 5,000; an indexed mesh needs at most that many
/// vertices. Oversized exports are remapped before submission, not truncated.
pub fn vertex_capacity()->usize{
    static CAPACITY:std::sync::OnceLock<usize>=std::sync::OnceLock::new();
    *CAPACITY.get_or_init(||if std::env::var_os("RRBTD6_LEGACY_RENDER_STORAGE").is_some(){10000}else{5000})
}
fn opaque_batching()->bool{
    static BATCH:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *BATCH.get_or_init(||std::env::var_os("RRBTD6_NO_MAP_BATCHING").is_none()&&std::env::var_os("RRBTD6_LEGACY_RENDER_STORAGE").is_none())
}

/// Keep triangle order and exact vertex attributes; only renumber references
/// when an exported array is too large for a single streaming buffer.
pub(crate) fn split_indexed_mesh(idx:&[u16],vcount:usize)->Vec<(Vec<u16>,Vec<u16>)>{
    const MAX_INDICES:usize=4998;
    if idx.len()<=MAX_INDICES&&vcount<=vertex_capacity()-10{return vec![(Vec::new(),idx.to_vec())];}
    idx.chunks(MAX_INDICES).map(|tris|{
        let mut map=std::collections::HashMap::new();let mut verts=Vec::new();
        let local=tris.iter().map(|&v|*map.entry(v).or_insert_with(||{verts.push(v);(verts.len()-1) as u16})).collect();
        (verts,local)
    }).collect()
}

#[cfg(test)]mod streaming_tests{
    #[test]fn remapping_preserves_sparse_and_multichunk_triangles(){
        for (count,vertices) in [(6,7000),(4998,7000),(15003,12000)]{
            let indices:Vec<u16>=(0..count).map(|i|((i*13+6999)%vertices) as u16).collect();
            let chunks=super::split_indexed_mesh(&indices,vertices);let mut restored=Vec::new();
            for (selection,local) in chunks{
                assert!(local.len()<5000);assert_eq!(local.len()%3,0);
                let count=if selection.is_empty(){vertices}else{selection.len()};assert!(count<super::vertex_capacity());
                restored.extend(local.iter().map(|&i|if selection.is_empty(){i}else{selection[i as usize]}));
            }
            assert_eq!(restored,indices);
        }
    }
}

/// The sprite / map program with its mod-shader markers (`mod_shaders`, spec 1.3): draw with
/// `sprite_vs()` / `sprite_fs()`, the stock text without the marker lines.
pub(crate) const SPRITE_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
// @rtd6-hook decl
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
    // @rtd6-hook vertex_out
}"#;

pub(crate) const SPRITE_FS: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
// @rtd6-hook decl
void main() {
    gl_FragColor = texture2D(Texture, uv) * color;
    // @rtd6-hook fragment_color gl_FragColor
}"#;

/// `SPRITE_VS` without its marker lines: byte for byte the program drawn before markers existed.
pub(crate) fn sprite_vs() -> &'static str {
    static S: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    S.get_or_init(|| crate::mod_shaders::stock(SPRITE_VS, crate::mod_shaders::Stage::Vertex))
}
/// `SPRITE_FS` without its marker lines.
pub(crate) fn sprite_fs() -> &'static str {
    static S: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    S.get_or_init(|| crate::mod_shaders::stock(SPRITE_FS, crate::mod_shaders::Stage::Fragment))
}

/// The sprite materials' pipeline: depth-tested, not depth-written, alpha blended or (`additive`)
/// added. Shared with mod overrides of the `sprites` target (`mod_shaders`).
pub(crate) fn sprite_params(additive: bool) -> MaterialParams {
    MaterialParams {
        pipeline_params: PipelineParams {
            depth_test: Comparison::LessOrEqual,
            depth_write: false,
            color_blend: Some(if additive {
                BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::One)
            } else {
                BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))
            }),
            ..Default::default()
        },
        ..Default::default()
    }
}

thread_local! {
    /// Transparent sprites (bloons, pops, projectiles): depth-tested but not depth-written, so
    /// their transparent corners don't hide what is drawn after them.
    static SPRITE_MAT: Material = load_material(ShaderSource::Glsl { vertex: sprite_vs(), fragment: sprite_fs() }, sprite_params(false))
        .expect("sprite shader");
    /// Additive sprites (glow beams: Ray of Doom's BeamLight quad is light on black).
    static ADD_MAT: Material = load_material(ShaderSource::Glsl { vertex: sprite_vs(), fragment: sprite_fs() }, sprite_params(true))
        .expect("additive sprite shader");
}

/// Runs `f` with the sprite material: a mod's `sprites` override while one is active in a match's
/// world pass (`mod_shaders`), else the stock one. Without mods this reads one thread-local flag.
fn with_sprite_mat<R>(additive: bool, f: impl FnOnce(&Material) -> R) -> R {
    if let Some(m) = crate::mod_shaders::sprite_override(additive) {
        return f(&m);
    }
    if additive { ADD_MAT.with(f) } else { SPRITE_MAT.with(f) }
}

/// `flat_sprite_tinted`, blended additively. With `beam` the texture's middle row runs the
/// whole length (a glow's cross-section as a continuous beam).
pub fn flat_sprite_additive(tex: &Texture2D, x: f32, y: f32, z: f32, w: f32, h: f32, pivot: [f32; 2], dir: [f32; 2], color: [u8; 4], beam: bool) {
    let fwd = vec2(dir[0], dir[1]).normalize_or_zero();
    let right = vec2(fwd.y, -fwd.x);
    let turn = MOD_VIEW.with(|v| v.get()).map(|b| turned(fwd, b.2));
    let v = |u: f32, vv: f32| {
        let position = match turn {
            Some((r3, f3)) => gl(x, y, z) + r3 * ((u - pivot[0]) * w) + f3 * ((vv - pivot[1]) * h),
            None => { let p = vec2(x, z) + right * ((u - pivot[0]) * w) + fwd * ((vv - pivot[1]) * h); gl(p.x, y, p.y) }
        };
        Vertex { position, uv: vec2(u, if beam { 0.5 } else { 1.0 - vv }), color, normal: Vec4::ZERO }
    };
    with_sprite_mat(true, |m| {
        gl_use_material(m);
        draw_geometry(&[v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)], &[0, 1, 2, 0, 2, 3], Some(tex));
        gl_use_default_material();
    });
}

thread_local! {
    /// A mod camera's billboard right / up (GL) and its Unity forward (`mod_camera`); `None`: the
    /// stock view (the sprites as before).
    static MOD_VIEW: std::cell::Cell<Option<(Vec3, Vec3, Vec3)>> = const { std::cell::Cell::new(None) };
}
pub fn set_mod_view(basis: Option<(Vec3, Vec3, Vec3)>) { MOD_VIEW.with(|v| v.set(basis)); }
/// A flat sprite under a mod camera: it keeps its length along its ground direction `fwd` and
/// turns about it to face the camera (Unity `view` forward). Its axes in GL space: (right, along).
fn turned(fwd: Vec2, view: Vec3) -> (Vec3, Vec3) {
    let along = vec3(fwd.x, 0.0, fwd.y);
    let mut right = along.cross(view);
    if right.length_squared() < 1e-8 { right = vec3(fwd.y, 0.0, -fwd.x); }
    let right = right.normalize();
    (gl(right.x, right.y, right.z), gl(along.x, along.y, along.z))
}

fn draw_sprite_mesh(mesh: &Mesh) {
    draw_sprite_geometry(&mesh.vertices,&mesh.indices,mesh.texture.as_ref());
}

fn draw_sprite_geometry(vertices:&[Vertex],indices:&[u16],texture:Option<&Texture2D>){
    with_sprite_mat(false, |m| {
        gl_use_material(m);
        draw_geometry(vertices,indices,texture);
        gl_use_default_material();
    });
}

/// RRBTD6_PIPELINE_BATCH_CHECK: overlapping translucent sprites (the sprite, additive and default
/// materials and two textures interleaved, at mixed depths) drawn with macroquad's forced break
/// on every material switch and without it: the same pixels, in fewer draw calls.
pub async fn verify_pipeline_batching() {
    let a = Texture2D::from_rgba8(2, 2, &[255, 40, 10, 255, 10, 255, 40, 160, 40, 10, 255, 200, 255, 255, 255, 90]);
    let b = Texture2D::from_rgba8(2, 2, &[20, 200, 255, 220, 255, 255, 0, 120, 255, 0, 255, 255, 0, 0, 0, 60]);
    a.set_filter(FilterMode::Linear);
    b.set_filter(FilterMode::Linear);
    let rt = render_target_ex(256, 256, RenderTargetParams { sample_count: 1, depth: true });
    let camera = Camera3D { position: vec3(0.0, 40.0, 40.0), target: Vec3::ZERO, up: Vec3::Y, projection: Projection::Orthographics, fovy: 60.0, aspect: Some(1.0), render_target: Some(rt.clone()), ..Default::default() };
    let mut runs = Vec::new();
    for forced in [true, false] {
        macroquad::set_pipeline_break(forced);
        set_camera(&camera);
        clear_background(BLACK);
        let _ = macroquad::take_draw_tags();
        macroquad::set_draw_tag("pipeline-check");
        for k in 0..72u32 {
            let (x, z) = ((k % 9) as f32 * 5.0 - 20.0, (k / 9) as f32 * 5.0 - 18.0);
            let y = (k % 7) as f32 * 0.7;
            let tex = if (k / 4) % 3 == 2 { &b } else { &a };
            let dir = [((k as f32) * 0.7).cos(), ((k as f32) * 0.7).sin()];
            match k % 6 {
                5 => flat_sprite_additive(tex, x, y, z, 9.0, 6.0, [0.5, 0.5], dir, [255, 200, 120, 200], k % 12 == 5),
                4 => draw_cube(gl(x, y, z), vec3(2.0, 2.0, 2.0), None, Color::from_rgba(120, 200, 80, 255)),
                _ => flat_sprite_tinted(tex, x, y, z, 8.0, 8.0, [0.5, 0.5], dir, [255, 255, 255, (120 + k * 2) as u8]),
            }
        }
        set_default_camera();
        let calls = macroquad::take_draw_tags().into_iter().find(|t| t.0 == "pipeline-check").map_or(0, |t| t.1);
        runs.push((calls, rt.texture.get_texture_data().bytes));
        next_frame().await;
    }
    macroquad::set_pipeline_break(false);
    macroquad::set_draw_tag("other");
    let (n, lit) = runs[0].1.chunks_exact(4).zip(runs[1].1.chunks_exact(4)).fold((0usize, 0usize), |(n, lit), (p, q)| (n + (p != q) as usize, lit + (p[0] | p[1] | p[2] != 0) as usize));
    eprintln!("pipeline-batch-check: {} draw calls with forced breaks, {} without; {n} of {lit} lit pixels differ", runs[0].0, runs[1].0);
}

/// Same submission as macroquad::draw_mesh, borrowing immutable mesh data.
pub async fn verify_sprite_submission(){
    let texture=Texture2D::from_rgba8(2,2,&[255,20,10,255,10,255,20,128,20,10,255,200,255,255,255,0]);
    texture.set_filter(FilterMode::Linear);
    let rt=render_target_ex(128,128,RenderTargetParams{sample_count:1,depth:true});
    let camera=Camera3D{position:vec3(0.0,20.0,20.0),target:Vec3::ZERO,up:Vec3::Y,projection:Projection::Orthographics,fovy:25.0,aspect:Some(1.0),render_target:Some(rt.clone()),..Default::default()};
    for case in 0..6{
        let a=case as f32*0.31;let (s,c)=a.sin_cos();
        let vertices=[(-7.0,-7.0,0.0,1.0),(7.0,-7.0,1.0,1.0),(7.0,7.0,1.0,0.0),(-7.0,7.0,0.0,0.0)].map(|(x,z,u,v)|Vertex{position:vec3(x*c+z*s,case as f32*0.1,z*c-x*s),uv:vec2(u,v),color:[255,180,230,200],normal:Vec4::ZERO});
        let indices=[0,1,2,0,2,3];let tex=if case%2==0{Some(&texture)}else{None};
        let render=|borrowed|{
            set_camera(&camera);clear_background(BLACK);
            if borrowed{draw_sprite_geometry(&vertices,&indices,tex);}else{
                SPRITE_MAT.with(|m|{gl_use_material(m);draw_mesh(&Mesh{vertices:vertices.to_vec(),indices:indices.to_vec(),texture:tex.cloned()});gl_use_default_material();});
            }
            set_default_camera();rt.texture.get_texture_data().bytes
        };
        let reference=render(false);assert!(reference.chunks_exact(4).any(|p|p[0]>0||p[1]>0||p[2]>0));assert_eq!(reference,render(true),"sprite submission pixel mismatch {case}");
    }
    eprintln!("sprite-submission-check: 6 exact GPU comparisons passed");
}

thread_local!{pub static GEOM_STATS:std::cell::Cell<(usize,usize)>=const{std::cell::Cell::new((0,0))};}
/// Same submission as macroquad::draw_mesh, borrowing immutable mesh data.
pub fn draw_geometry(vertices:&[Vertex],indices:&[u16],texture:Option<&Texture2D>){
    GEOM_STATS.with(|c|{let (n,v)=c.get();c.set((n+1,v+vertices.len()));});
    // DrawMode is private in macroquad. Prime the identical public mesh state
    // without allocating arrays; its empty submission coalesces with the data.
    draw_mesh(&Mesh{vertices:Vec::new(),indices:Vec::new(),texture:texture.cloned()});
    let gl=unsafe{get_internal_gl()}.quad_gl;
    gl.geometry(vertices,indices);
}

/// `Camera.orthographicSize` of the in-game camera (half the view height).
pub const ORTHO_SIZE: f32 = 100.458_946;
pub const PITCH_DEG: f32 = 60.0;

pub fn gl(x: f32, y: f32, z: f32) -> Vec3 {
    vec3(x, y, -z)
}

/// Settings > Map Decorations: the BTD6 EventName whose HolidaySkin objects show (0: none;
/// 1 Halloween, 2 Christmas, 4 Easter, 5 Fireworks, 6 FourthOfJuly, 7 BastilleDay), or
/// advanced::AUTO_EVENT: today's (advanced::calendar_event). Display only, per player.
static DECORATIONS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(crate::advanced::AUTO_EVENT);
pub fn set_decorations(event: u8) { DECORATIONS.store(event, std::sync::atomic::Ordering::Relaxed); }
pub fn decorations() -> u8 {
    match DECORATIONS.load(std::sync::atomic::Ordering::Relaxed) {
        crate::advanced::AUTO_EVENT => {
            let (y, m, d) = crate::advanced::local_date();
            crate::advanced::calendar_event(y, m, d)
        }
        e => e,
    }
}

pub struct Model {
    /// CPU meshes retained for streaming/transformed draws. Before directly
    /// editing map geometry/materials, call `invalidate_map_geometry`.
    pub parts: Vec<Mesh>,
    pub names: Vec<String>,
    paths: Vec<String>,
    hidden: Vec<bool>,
    /// Per part: hidden by its caller (removeables sold, the home island's removed objects,
    /// animated stand-ins); `hidden` is this or hidden by Map Decorations.
    base_hidden: Vec<bool>,
    /// Per part: the decoration events that show it (meta.json "events": under a map's or the
    /// home island's EnableEventObjects / DisableEventObjects, tools/assets/export_model.py
    /// EVENTS); None for every part shown whatever the setting.
    events: Vec<Option<Vec<u8>>>,
    /// The DECORATIONS value `events` was last applied for.
    decor: u8,
    /// Per part: the NinjaKiwi/BTD6/Gradient_3Color ramp, if that's its shader.
    pub grads: Vec<Option<Grad>>,
    /// Per part: its material drawn with the game's translated shader (water, waterfalls...).
    pub fx: Vec<Option<crate::fx::Fx>>,
    /// Stable render queue order, computed once when the model is loaded.
    transparent_order: Vec<usize>,
    gpu_map:Option<crate::static_map::Geometry>,
    /// Per part: 0 opaque, 1 alpha blended, 2 additive (a map scene's transparent standard
    /// materials, tools/assets/export_map_blend.py's blend.json), drawn after the opaque parts.
    pub blend: Vec<u8>,
    /// Per part: moved by the map's prop animation (motion_paths.json, map_motion.rs), so drawn
    /// from its live vertices instead of the static map batches.
    pub dynamic: Vec<bool>,
    /// Per part: its vertices and indices as static GPU buffers, made on the first instanced draw.
    gpu_parts: std::cell::RefCell<Vec<Option<(miniquad::BufferId, miniquad::BufferId)>>>,
    /// The prefab's CustomRotationAnimator / CustomScaleAnimator tweens (tweens.json,
    /// tools/assets/export_tweens.py), deepest first, with the meshes they move.
    pub tweens: Vec<Tween>,
}

/// UnityEngine.AnimationCurve: keys (time, value, inSlope, outSlope), Hermite between them, held
/// at the end values outside.
#[derive(Clone, Debug, Default)]
pub struct Curve(Vec<[f32; 4]>);

impl Curve {
    pub fn eval(&self, t: f32) -> f32 {
        let k = &self.0;
        let Some(first) = k.first() else { return 0.0 };
        if k.len() == 1 || t <= first[0] {
            return first[1];
        }
        let last = k[k.len() - 1];
        if t >= last[0] {
            return last[1];
        }
        let i = k.windows(2).position(|w| t < w[1][0]).unwrap_or(k.len() - 2);
        let (a, b) = (k[i], k[i + 1]);
        let dt = b[0] - a[0];
        if dt <= 0.0 || !a[3].is_finite() || !b[2].is_finite() {
            return a[1];
        }
        let s = (t - a[0]) / dt;
        let (s2, s3) = (s * s, s * s * s);
        let (h00, h10, h01, h11) = (2.0 * s3 - 3.0 * s2 + 1.0, s3 - 2.0 * s2 + s, -2.0 * s3 + 3.0 * s2, s3 - s2);
        h00 * a[1] + h10 * dt * a[3] + h01 * b[1] + h11 * dt * b[2]
    }
}

/// One CustomAnimationComponent: its curve, duration and speed, looping or held at the end.
#[derive(Clone, Debug)]
pub struct TweenAnim {
    curve: Curve,
    duration: f32,
    speed: f32,
    looping: bool,
    /// Rotation: turns per duration, angle offset (degrees) and the local axis.
    turns: f32,
    offset: f32,
    axis: Vec3,
}

impl TweenAnim {
    /// CustomAnimationComponent.Update (@0x1804e2830): progress = seconds / duration x speed from
    /// when it was enabled; looping, its fraction; else at most 1. Then the curve at it.
    fn value(&self, seconds: f32) -> f32 {
        let p = seconds / self.duration.max(1e-6) * self.speed;
        self.curve.eval(if self.looping { p.rem_euclid(1.0) } else { p.min(1.0) })
    }

    fn parse(v: &serde_json::Value) -> Option<TweenAnim> {
        let keys = v["keys"].as_array()?.iter().filter_map(|k| {
            let k = k.as_array()?;
            Some([k.first()?.as_f64()? as f32, k.get(1)?.as_f64()? as f32, k.get(2)?.as_f64()? as f32, k.get(3)?.as_f64()? as f32])
        }).collect();
        let f = |n: &str, d: f64| v[n].as_f64().unwrap_or(d) as f32;
        let axis = v["axis"].as_array().map_or(Vec3::Y, |a| { let c = |i: usize, d: f64| a.get(i).and_then(|x| x.as_f64()).unwrap_or(d) as f32; vec3(c(0, 0.0), c(1, 1.0), c(2, 0.0)) });
        Some(TweenAnim { curve: Curve(keys), duration: f("duration", 1.0), speed: f("speed", 1.0), looping: v["loop"].as_bool().unwrap_or(false), turns: f("turns", 1.0), offset: f("offset", 0.0), axis })
    }
}

/// A tweened object of the prefab: its parent chain and position (`p`, export model space), its
/// own rotation and scale, and the animators that replace them (CustomRotationAnimator: its
/// localRotation = AngleAxis(curve x turns x 360 + offset, axis); CustomScaleAnimator: its
/// localScale = the starting scale x curve).
#[derive(Clone, Debug)]
pub struct Tween {
    meshes: Vec<usize>,
    p: Mat4,
    p_inv: Mat4,
    base_inv: Mat4,
    base_rot: Quat,
    base_scale: Vec3,
    rot: Option<TweenAnim>,
    scale: Option<TweenAnim>,
}

impl Tween {
    /// The move from the exported pose to this one, `seconds` after the projectile was made.
    fn matrix(&self, seconds: f32) -> Mat4 {
        let r = self.rot.as_ref().map_or(self.base_rot, |a| Quat::from_axis_angle(a.axis.normalize_or_zero(), (a.value(seconds) * a.turns * 360.0 + a.offset).to_radians()));
        let s = self.scale.as_ref().map_or(self.base_scale, |a| self.base_scale * a.value(seconds));
        self.p * Mat4::from_scale_rotation_translation(s, r, Vec3::ZERO) * self.base_inv * self.p_inv
    }
}

/// tweens.json for a model whose meshes came from meta.json parts `mesh_part` (by mesh).
fn load_tweens(dir: &Path, mesh_part: &[usize]) -> Vec<Tween> {
    let Some(v) = std::fs::read_to_string(dir.join("tweens.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { return Vec::new() };
    let mut out = Vec::new();
    for t in v["targets"].as_array().into_iter().flatten() {
        let parts: Vec<usize> = t["parts"].as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|x| x as usize)).collect();
        let meshes: Vec<usize> = (0..mesh_part.len()).filter(|&m| parts.contains(&mesh_part[m])).collect();
        let p: Vec<f32> = t["p"].as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
        let b: Vec<f32> = t["base"].as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
        if meshes.is_empty() || p.len() != 16 || b.len() != 7 {
            continue;
        }
        // (Row-major in the file.)
        let p = Mat4::from_cols_array(&p.try_into().unwrap()).transpose();
        let (base_rot, base_scale) = (Quat::from_xyzw(b[0], b[1], b[2], b[3]).normalize(), vec3(b[4], b[5], b[6]));
        let base = Mat4::from_scale_rotation_translation(base_scale, base_rot, Vec3::ZERO);
        let (rot, scale) = (TweenAnim::parse(&t["rot"]), TweenAnim::parse(&t["scale"]));
        if base.determinant().abs() < 1e-12 || p.determinant().abs() < 1e-12 || (rot.is_none() && scale.is_none()) {
            continue;
        }
        out.push(Tween { meshes, p, p_inv: p.inverse(), base_inv: base.inverse(), base_rot, base_scale, rot, scale });
    }
    out
}

/// NinjaKiwi/BTD6/Gradient_3Color (DXBC): per pixel, t = mesh UV v; below `_Middle` it blends
/// _ColorBot -> _ColorMid over [0, middle], above it _ColorMid -> _ColorTop over [middle, 1].
#[derive(Clone, Copy)]
pub struct Grad {
    pub bot: Vec4,
    pub mid: Vec4,
    pub top: Vec4,
    pub middle: f32,
}

pub(crate) const GRAD_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying highp float v;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    v = 1.0 - texcoord.y;
}"#;

pub(crate) const GRAD_FS: &str = r#"#version 100
precision mediump float;
varying highp float v;
uniform vec4 Bot;
uniform vec4 Mid;
uniform vec4 Top;
uniform float Middle;
void main() {
    vec4 hi = mix(Mid, Top, (v - Middle) / (1.0 - Middle));
    vec4 lo = mix(Bot, Mid, v / Middle);
    gl_FragColor = (v >= Middle ? hi : vec4(0.0)) + (Middle >= v ? lo : vec4(0.0));
}"#;

thread_local! {
    static GRAD_MAT: std::cell::OnceCell<Option<Material>> = const { std::cell::OnceCell::new() };
    /// Opaque map / prop meshes: depth-tested and depth-written, so the hollow logs, bridges
    /// and tunnels hide the bloon sprites under them (sprites are depth-tested, not written).
    static OPAQUE_MAT: Material = load_material(ShaderSource::Glsl { vertex: sprite_vs(), fragment: sprite_fs() }, opaque_params())
    .expect("opaque shader");
}

/// The opaque map material's pipeline (shared with the `map` target's overrides, `mod_shaders`).
pub(crate) fn opaque_params() -> MaterialParams {
    MaterialParams {
        pipeline_params: PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, ..Default::default() },
        ..Default::default()
    }
}
/// `f` with the opaque map material: a mod's `map` override in a match's world pass, else stock.
fn with_opaque_mat<R>(f: impl FnOnce(&Material) -> R) -> R {
    if let Some(m) = crate::mod_shaders::map_override() { return f(&m); }
    OPAQUE_MAT.with(f)
}

fn draw_grad(mesh: &Mesh, g: &Grad) {
    GRAD_MAT.with(|m| {
        let m = m.get_or_init(|| {
            load_material(
                ShaderSource::Glsl { vertex: GRAD_VS, fragment: GRAD_FS },
                MaterialParams {
                    pipeline_params: PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, ..Default::default() },
                    uniforms: vec![
                        UniformDesc::new("Bot", UniformType::Float4),
                        UniformDesc::new("Mid", UniformType::Float4),
                        UniformDesc::new("Top", UniformType::Float4),
                        UniformDesc::new("Middle", UniformType::Float1),
                    ],
                    ..Default::default()
                },
            )
            .ok()
        });
        match m {
            Some(m) => {
                m.set_uniform("Bot", g.bot);
                m.set_uniform("Mid", g.mid);
                m.set_uniform("Top", g.top);
                m.set_uniform("Middle", g.middle);
                gl_use_material(m);
                draw_mesh(mesh);
                gl_use_default_material();
            }
            None => draw_mesh(mesh),
        }
    });
}

impl Model {
    pub async fn load(dir: &Path) -> Option<Model> {
        let worker_dir=dir.to_owned();
        let (meta,vb,ib,cb,nb)=crate::load_work::spawn(move||{
            let meta:serde_json::Value=serde_json::from_str(&std::fs::read_to_string(worker_dir.join("meta.json")).ok()?).ok()?;
            Some((meta,crate::packed::read(&worker_dir.join("verts.bin")).ok()?,crate::packed::read(&worker_dir.join("idx.bin")).ok()?,crate::packed::read(&worker_dir.join("colors.bin")).unwrap_or_default(),
                  crate::packed::read(&worker_dir.join("normals.bin")).unwrap_or_default()))
        }).await?;
        let mut budget=crate::load_work::Budget::new();
        let f = |o: usize| f32::from_le_bytes(vb[o..o + 4].try_into().unwrap());
        let mut parts = Vec::new();
        // Each mesh's meta.json part (a part split in pieces gives several): for tweens.json.
        let mut mesh_part: Vec<usize> = Vec::new();
        let mut part_mats: Vec<String> = Vec::new();
        let mut names = Vec::new();
        let mut scene_paths = Vec::new();
        // Parts exported "inactive" (a removeable's sale shows them: map_motion.rs sold rigs).
        let mut inactive = Vec::new();
        let mut events = Vec::new();
        let mut grads = Vec::new();
        let mut fxs = Vec::new();
        // Every part texture decoded up front, in parallel.
        let mut names_t: Vec<String> = meta["parts"].as_array()?.iter().filter_map(|p| p["texture"].as_str().map(str::to_string)).collect();
        // Textures of translated-shader materials (noise, distortion...).
        for p in meta["parts"].as_array()? {
            if let Some(t) = p["props"]["textures"].as_object() {
                names_t.extend(t.values().filter_map(|x| x["file"].as_str().map(str::to_string)));
            }
        }
        names_t.sort();
        names_t.dedup();
        let paths: Vec<std::path::PathBuf> = names_t.iter().map(|t| dir.join(t)).collect();
        // Tower / sub-tower models share textures through the cache; a map's are its own.
        let share = !dir.file_name().is_some_and(|n| n.to_string_lossy().starts_with("map_"));
        let cache: std::collections::HashMap<String, Option<Texture2D>> = if share {
            let keys: Vec<Option<TexKey>> = paths.iter().map(|p| tex_key(p, false)).collect();
            // (One with the game's compressed data uploads that here instead of being decoded.)
            let todo: Vec<std::path::PathBuf> = paths
                .iter()
                .zip(&keys)
                .filter(|(p, k)| k.as_ref().is_some_and(|k| cached_tex(k).is_none() && cache_tex_bct(k, p).is_none()))
                .map(|(p, _)| p.clone())
                .collect();
            let worker_paths=todo.clone();let decoded=crate::load_work::spawn(move||decode_batch(&worker_paths)).await;
            let mut imgs:std::collections::HashMap<_,_>=todo.into_iter().zip(decoded).collect();
            let mut cache=std::collections::HashMap::new();
            for (name,(path,key)) in names_t.into_iter().zip(paths.iter().zip(keys)){
                let texture=if let Some(key)=key{
                    if let Some(texture)=cached_tex(&key){Some(texture)}else{
                        if let Some(img)=imgs.remove(path).flatten(){Some(cache_tex_cooperative(&key,&img).await)}else{None}
                    }
                }else{None};cache.insert(name,texture);
                budget.checkpoint().await;
            }cache
        } else {
            // Map textures (up to 4096^2) are seen at about the window's width: below 2048 px the
            // full-size level is never what the game's trilinear sampling shows, so it's
            // uploaded as its 2x box-filtered mip (a quarter of the memory).
            let half = screen_width() * screen_dpi_scale() <= 2048.0;
            // (One uploaded at full size, with the game's compressed data, uploads that: the
            // halved ones keep their box-filtered mip.)
            let compressed: Vec<bool> = paths.iter().map(|p| bct_size(p).is_some_and(|(w, h)| !(half && w > 2048 && h > 1024))).collect();
            let worker_paths: Vec<std::path::PathBuf> = paths.iter().zip(&compressed).filter(|(_, c)| !**c).map(|(p, _)| half_variant(p)).collect();
            let mut imgs=crate::load_work::spawn(move||decode_batch(&worker_paths)
                .into_iter()
                .map(|i| i.map(|i| if half && i.width > 2048 && i.height > 1024 { half_size(&i) } else { i }))
                .collect::<Vec<_>>()).await.into_iter();
            let mut cache=std::collections::HashMap::new();
            for ((name,path),c) in names_t.into_iter().zip(&paths).zip(compressed){
                let texture=if c{upload_bct(path,false)}else if let Some(img)=imgs.next().flatten(){Some(upload_cooperative(&img,false).await)}else{None};
                cache.insert(name,texture);budget.checkpoint().await;
            }
            cache
        };
        for (part_index, p) in meta["parts"].as_array()?.iter().enumerate() {
            let (voff, vcount) = (p["voff"].as_u64()? as usize, p["vcount"].as_u64()? as usize);
            let (ioff, icount) = (p["ioff"].as_u64()? as usize, p["icount"].as_u64()? as usize);
            // A part past the end of verts.bin / idx.bin (a truncated or stale export): skipped
            // (slicing past the end panicked).
            let end = |off: usize, count: usize, size: usize| off.checked_add(count).and_then(|n| n.checked_mul(size));
            if end(voff, vcount, 20).is_none_or(|e| e > vb.len()) || end(ioff, icount, 4).is_none_or(|e| e > ib.len()) {
                eprintln!("model {}: part {part_index} lies past the end of its data; skipped", dir.display());
                continue;
            }
            // Material tint: one colour, or Gradient_3Color's bottom / mid / top ramp.
            let tint: Vec<[f32; 4]> = p["tint"]
                .as_array()
                .map(|a| a.iter().map(|c| {
                    [0, 1, 2, 3].map(|i| c.get(i).and_then(|x| x.as_f64()).unwrap_or(1.0) as f32)
                }).collect())
                .unwrap_or_else(|| vec![[1.0; 4]]);
            // Exports before "middle" was recorded: Gradient_3Color's default.
            let grad = (tint.len() == 3 && p["shader"].as_str().is_none_or(|s| s == "NinjaKiwi/BTD6/Gradient_3Color")).then(|| Grad {
                bot: Vec4::from_array(tint[0]),
                mid: Vec4::from_array(tint[1]),
                top: Vec4::from_array(tint[2]),
                middle: p["middle"].as_f64().unwrap_or(0.5).clamp(1e-3, 1.0 - 1e-3) as f32,
            });
            let colour = if grad.is_some() || p["shader_file"].is_string() { [255; 4] } else { tint[0].map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8) };
            let coff = p["coff"].as_u64().map(|c| c as usize).filter(|c| (c + vcount) * 4 <= cb.len());
            // normals.bin (translated-shader parts): Unity world space, to GL like positions.
            let noff = p["noff"].as_u64().map(|c| c as usize).filter(|c| (c + vcount) * 12 <= nb.len());
            let nf = |o: usize| f32::from_le_bytes(nb[o..o + 4].try_into().unwrap());
            let verts: Vec<Vertex> = (0..vcount)
                .map(|k| {
                    let o = (voff + k) * 20;
                    Vertex {
                        position: gl(f(o), f(o + 4), f(o + 8)),
                        uv: vec2(f(o + 12), 1.0 - f(o + 16)),
                        color: coff.map_or(colour, |c| cb[(c + k) * 4..(c + k) * 4 + 4].try_into().unwrap()),
                        normal: noff.map_or(Vec4::ZERO, |c| { let o = (c + k) * 12; gl(nf(o), nf(o + 4), nf(o + 8)).extend(0.0) }),
                    }
                })
                .collect();
            let idx: Vec<u16> = (0..icount)
                .map(|k| u32::from_le_bytes(ib[(ioff + k) * 4..(ioff + k) * 4 + 4].try_into().unwrap()) as u16)
                .collect();
            let tex = p["texture"].as_str().and_then(|t| cache.get(t).cloned().flatten());
            if idx.is_empty(){continue;}
            // An index past the part's vertices (a bad export) would read another mesh's.
            if idx.iter().any(|&i| i as usize >= verts.len()) {
                eprintln!("model {}: part {part_index} has indices past its vertices; skipped", dir.display());
                continue;
            }
            let chunks=if vertex_capacity()==10000&&verts.len()<=9990{
                // Retain the original redundant arrays for a faithful same-build A/B.
                idx.chunks(4998).map(|i|(Vec::new(),i.to_vec())).collect()
            }else{split_indexed_mesh(&idx,verts.len())};
            for (selection,ci) in chunks {
                let cv=if selection.is_empty(){verts.clone()}else{selection.iter().map(|&i|verts[i as usize]).collect()};
                mesh_part.push(part_index);
                parts.push(Mesh { vertices: cv, indices: ci, texture: tex.clone() });
                names.push(p["name"].as_str().unwrap_or("").to_string());
                part_mats.push(p["material"].as_str().unwrap_or("").to_string());
                scene_paths.push(p["path"].as_str().unwrap_or("").to_string());
                inactive.push(p["inactive"] == true);
                events.push(p["events"].as_array().map(|a| a.iter().filter_map(|e| e.as_u64()).map(|e| e as u8).collect::<Vec<u8>>()));
                grads.push(grad);
                fxs.push(crate::fx::Fx::new(dir, p, |f| cache.get(f).cloned().flatten()));
                budget.checkpoint().await;
            }
        }
        // blend.json: the scene's transparent materials by name (alpha / add).
        let blend_by: std::collections::HashMap<String, String> = std::fs::read_to_string(dir.join("blend.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let blend: Vec<u8> = part_mats.iter().zip(&fxs).map(|(m, fx)| if fx.is_some() { 0 } else { match blend_by.get(m).map(String::as_str) { Some("add") => 2, Some(_) => 1, None => 0 } }).collect();
        let moving: std::collections::HashSet<String> = std::fs::read_to_string(dir.join("motion_paths.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let dynamic: Vec<bool> = scene_paths.iter().map(|p| moving.contains(p)).collect();
        let mut transparent_order: Vec<usize> = (0..parts.len()).filter(|&i| fxs[i].as_ref().is_some_and(|f| f.shader.transparent)).collect();
        transparent_order.sort_by_key(|&i| fxs[i].as_ref().map_or(0, |f| f.queue));
        let hidden = inactive;
        let tweens = load_tweens(dir, &mesh_part);
        let mut model=Model { parts, names, paths: scene_paths, base_hidden: hidden.clone(), hidden, events, decor: u8::MAX, grads, fx: fxs, transparent_order,gpu_map:None, blend, dynamic, gpu_parts: Default::default(), tweens };
        model.sync_decorations();
        if dir.file_name().is_some_and(|n|n.to_string_lossy().starts_with("map_")){
            model.gpu_map=crate::static_map::Geometry::build(&model,&mut budget).await;
            if std::env::var_os("RRBTD6_TIMING").is_some(){if let Some(g)=&model.gpu_map{let (runs,bytes)=g.resource_sizes();eprintln!("static-map: {runs} immutable draws, {bytes} buffer bytes");}}
        }
        Some(model)
    }

    /// A map's removeable bought or back again (Game::logic hide_parts).
    pub fn set_part_hidden(&mut self, part: usize, hidden: bool) {
        let off = self.decoration_off(part);
        if let Some(h) = self.hidden.get_mut(part) {
            *h = hidden || off;
            self.base_hidden[part] = hidden;
        }
    }

    /// Whether the Map Decorations setting hides part `part`.
    fn decoration_off(&self, part: usize) -> bool {
        self.events.get(part).and_then(|e| e.as_ref()).is_some_and(|e| !e.contains(&self.decor))
    }

    /// Shows the parts of the chosen decoration event and hides the other events' (at load and
    /// when Settings > Map Decorations changes).
    pub fn sync_decorations(&mut self) {
        let e = decorations();
        if e == self.decor { return; }
        self.decor = e;
        for i in 0..self.hidden.len() {
            if self.events.get(i).is_some_and(|e| e.is_some()) {
                self.hidden[i] = self.base_hidden[i] || self.decoration_off(i);
            }
        }
    }

    /// Also hide every part whose path doesn't start with one of `prefixes` ("path$": exactly
    /// that path; "-prefix": hide those even if another entry matches); returns the previous
    /// state for `restore_hidden`.
    pub fn isolate(&mut self, prefixes: &[String]) -> Vec<bool> {
        let saved = self.hidden.clone();
        for (hidden, path) in self.hidden.iter_mut().zip(&self.paths) {
            if !path_shown(prefixes, path) { *hidden = true; }
        }
        saved
    }
    pub fn restore_hidden(&mut self, saved: Vec<bool>) { self.hidden = saved; }
}

/// Model::isolate's test for one scene path.
pub fn path_shown(prefixes: &[String], path: &str) -> bool {
    let matches = |p: &str| p.strip_suffix('$').map_or(path.starts_with(p), |exact| path == exact);
    prefixes.iter().any(|p| !p.starts_with('-') && matches(p))
        && !prefixes.iter().any(|p| p.strip_prefix('-').is_some_and(matches))
}

impl Model {

    /// Replace a precise scene subtree only once its animated model is ready.
    pub fn hide_subtree(&mut self, path: &str) -> bool {self.set_subtree_hidden(path,true)}
    pub fn set_subtree_hidden(&mut self, path: &str, hidden:bool) -> bool {
        let mut found = false;
        for (i, candidate) in self.paths.iter().enumerate() {
            if candidate == path || candidate.strip_prefix(path).is_some_and(|s| s.starts_with('/')) {
                self.hidden[i] = hidden || self.decoration_off(i);
                self.base_hidden[i] = hidden;
                found = true;
            }
        }
        found
    }

    /// Whether Map Decorations hides any part at or under `path` (the home island's animated
    /// stand-ins for scene objects an event swaps out: home_world.rs).
    pub fn decoration_off_under(&self, path: &str) -> bool {
        self.subtree_parts(path).into_iter().any(|i| self.decoration_off(i))
    }

    /// The Map Decorations event the parts are shown for (`sync_decorations`).
    pub fn decoration_event(&self) -> u8 { self.decor }

    pub fn subtree_parts(&self, path: &str) -> Vec<usize> {
        self.paths.iter().enumerate().filter_map(|(i, candidate)|
            (candidate == path || candidate.strip_prefix(path).is_some_and(|s| s.starts_with('/'))).then_some(i)).collect()
    }

    pub fn parts_at_path(&self, path: &str) -> Vec<usize> {
        self.paths.iter().enumerate().filter_map(|(i,p)|(p==path).then_some(i)).collect()
    }

    /// Opaque parts first, then the transparent translated-shader ones (water ripples, edges,
    /// waterfalls) by render queue, as Unity orders them.
    pub fn draw(&self) {
        self.draw_inner(opaque_batching(),get_time() as f32);
    }
    /// With shader time `time` rather than the clock.
    pub fn draw_with_time(&self, time: f32) { self.draw_inner(opaque_batching(), time); }

    /// Identity-transform, unclipped map pass. Menu worlds and mutable prop
    /// models deliberately retain the streaming path.
    pub fn draw_map(&self,viewport:Option<(i32,i32,i32,i32)>){self.draw_map_inner(viewport,get_time() as f32);}
    /// Drop immutable buffers before editing a map's vertices, indices or
    /// materials. Visibility changes already use the safe streaming fallback.
    #[allow(dead_code)]
    pub fn invalidate_map_geometry(&mut self){self.gpu_map=None;}
    fn draw_map_inner(&self,viewport:Option<(i32,i32,i32,i32)>,time:f32)->Option<crate::static_map::DrawStats>{
        let Some(gpu)=self.gpu_map.as_ref().filter(|_|std::env::var_os("RRBTD6_PARTS").is_none())else{self.draw_inner(opaque_batching(),time);return None;};
        gl_use_default_material();
        let vp=unsafe{get_internal_gl()}.quad_gl.get_projection_matrix()*Mat4::from_scale(vec3(1.0,1.0,-1.0));
        let stats=gpu.draw(&self.hidden,viewport,|i|{
            match (&self.grads[i],&self.fx[i]){
                (_,Some(fx))=>fx.draw(&self.parts[i],vp,time),
                (Some(g),None)=>draw_grad(&self.parts[i],g),
                (None,None)=>with_opaque_mat(|mat|{gl_use_material(mat);draw_mesh(&self.parts[i]);gl_use_default_material();}),
            }
        });
        self.draw_blended();
        for &i in &self.transparent_order{if !self.hidden[i]{if let Some(fx)=&self.fx[i]{fx.draw(&self.parts[i],vp,time);}}}
        gl_use_default_material();Some(stats)
    }

    fn draw_inner(&self,batch:bool,time:f32) {
        let vp = unsafe { get_internal_gl() }.quad_gl.get_projection_matrix() * Mat4::from_scale(vec3(1.0, 1.0, -1.0));
        let range: Option<(usize, usize)> = std::env::var("RRBTD6_PARTS").ok().and_then(|v| {
            let (a, b) = v.split_once("..")?;
            Some((a.parse().ok()?, b.parse().ok()?))
        });
        with_opaque_mat(|mat| {
            let mut opaque=false;
            for (i, ((m, g), fx)) in self.parts.iter().zip(&self.grads).zip(&self.fx).enumerate() {
                if self.hidden[i] || self.blend.get(i).is_some_and(|&b| b > 0) { continue; }
                if range.is_some_and(|(a, b)| i < a || i >= b) {
                    continue;
                }
                match (g, fx) {
                    (_, Some(fx)) if fx.shader.transparent => {}
                    (_, Some(fx)) => {if opaque{gl_use_default_material();opaque=false;}fx.draw(m, vp, time);},
                    (Some(g), None) => {if opaque{gl_use_default_material();opaque=false;}draw_grad(m, g);},
                    (None, None) => {
                        // Preserve primitive order, but keep compatible opaque parts
                        // on the same pipeline. Resetting it breaks macroquad batching.
                        if !opaque{gl_use_material(mat);opaque=true;}
                        draw_mesh(m);
                        if !batch{gl_use_default_material();opaque=false;}
                    }
                }
            }
            if opaque{gl_use_default_material();}
        });
        self.draw_blended();
        for &i in &self.transparent_order {
            if self.hidden[i] { continue; }
            if let Some(fx) = &self.fx[i] {
                fx.draw(&self.parts[i], vp, time);
            }
        }
    }

    /// The parts with a transparent standard material: alpha blended or additive, depth tested
    /// and not written (Unity's transparent queue), after the opaque ones.
    fn draw_blended(&self) {
        if !self.blend.iter().any(|&b| b > 0) {
            return;
        }
        for (i, m) in self.parts.iter().enumerate() {
            let b = self.blend.get(i).copied().unwrap_or(0);
            if b == 0 || self.hidden[i] {
                continue;
            }
            with_sprite_mat(b == 2, gl_use_material);
            draw_mesh(m);
            gl_use_default_material();
        }
    }

    /// Draw with a yaw (radians, about +y, Unity convention: +z forward) and offset (Unity world).
    pub fn draw_at(&self, pos: [f32; 3], yaw: f32, scratch: &mut Vec<Vertex>) {
        static INSTANCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let instance = *INSTANCE.get_or_init(|| std::env::var_os("RRBTD6_NO_MESH_INSTANCE").is_none() && unsafe { get_internal_gl() }.quad_context.info().backend == miniquad::Backend::OpenGl);
        self.draw_at_with(pos, yaw, scratch, instance);
    }

    /// `draw_at` for a projectile `seconds` old: a model with tweens is posed on the CPU (each
    /// tweened mesh moved by its tweens, deepest first), else as `draw_at`.
    pub fn draw_at_aged(&self, pos: [f32; 3], yaw: f32, seconds: f32, scratch: &mut Vec<Vertex>) {
        if self.tweens.is_empty() {
            return self.draw_at(pos, yaw, scratch);
        }
        self.draw_posed(pos, yaw, seconds, scratch, None);
    }

    /// `draw_at_aged` posed on the CPU, the vertex colours multiplied by `tint` (a mod's; the GPU
    /// instances share one buffer, so a tinted model can't be one). Translated-shader parts don't
    /// read the vertex colour.
    pub fn draw_posed(&self, pos: [f32; 3], yaw: f32, seconds: f32, scratch: &mut Vec<Vertex>, tint: Option<[u8; 3]>) {
        let mut moves: Vec<Option<Mat4>> = vec![None; self.parts.len()];
        for t in &self.tweens {
            let m = t.matrix(seconds);
            for &i in &t.meshes {
                moves[i] = Some(m * moves[i].unwrap_or(Mat4::IDENTITY));
            }
        }
        let (s, c) = yaw.sin_cos();
        for (i, m) in self.parts.iter().enumerate() {
            let mv = moves[i];
            scratch.clear();
            scratch.extend(m.vertices.iter().map(|vx| {
                // (Stored in GL space: z flipped from the export's.)
                let (mut x, mut y, mut z) = (vx.position.x, vx.position.y, -vx.position.z);
                let (mut nx, mut ny, mut nz) = (vx.normal.x, vx.normal.y, -vx.normal.z);
                if let Some(mv) = mv {
                    let p = mv.transform_point3(vec3(x, y, z));
                    let n = mv.transform_vector3(vec3(nx, ny, nz)).normalize_or_zero();
                    (x, y, z, nx, ny, nz) = (p.x, p.y, p.z, n.x, n.y, n.z);
                }
                let (rx, rz) = (x * c + z * s, -x * s + z * c);
                let normal = gl(nx * c + nz * s, ny, -nx * s + nz * c).extend(0.0);
                Vertex { position: gl(rx + pos[0], y + pos[1], rz + pos[2]), normal, color: crate::mod_visual::multiply(vx.color.into(), tint).into(), ..*vx }
            }));
            if let Some(fx) = self.fx.get(i).and_then(|f| f.as_ref()) {
                let vp = unsafe { get_internal_gl() }.quad_gl.get_projection_matrix() * Mat4::from_scale(vec3(1.0, 1.0, -1.0));
                fx.draw(&Mesh { vertices: scratch.clone(), indices: m.indices.clone(), texture: None }, vp, get_time() as f32);
                continue;
            }
            draw_geometry(scratch, &m.indices, m.texture.as_ref());
        }
    }

    /// `draw_at`, instanced on the GPU or (`instance` false) transformed on the CPU.
    pub fn draw_at_with(&self, pos: [f32; 3], yaw: f32, scratch: &mut Vec<Vertex>, instance: bool) {
        let (s, c) = yaw.sin_cos();
        for (i, m) in self.parts.iter().enumerate() {
            // The GPU places the part (macroquad's instanced draw call, kept in its place in the
            // draw order and merged with the next draw of the same part): no per-vertex work or
            // upload on the CPU. A part with the game's translated shader keeps the CPU path.
            if instance && self.fx.get(i).is_none_or(|f| f.is_none()) && !m.indices.is_empty() {
                let gl = unsafe { get_internal_gl() };
                let mut cache = self.gpu_parts.borrow_mut();
                if cache.len() < self.parts.len() {
                    cache.resize(self.parts.len(), None);
                }
                let (vb, ib) = *cache[i].get_or_insert_with(|| {
                    (gl.quad_context.new_buffer(miniquad::BufferType::VertexBuffer, miniquad::BufferUsage::Immutable, miniquad::BufferSource::slice(&m.vertices)),
                     gl.quad_context.new_buffer(miniquad::BufferType::IndexBuffer, miniquad::BufferUsage::Immutable, miniquad::BufferSource::slice(&m.indices)))
                });
                if gl.quad_gl.geometry_instanced(vb, ib, m.indices.len() as i32, m.texture.as_ref().map(|t| t.raw_miniquad_id()), [pos[0], pos[1], pos[2], 0.0, c, s, 0.0, 0.0]) {
                    continue;
                }
            }
            scratch.clear();
            scratch.extend(m.vertices.iter().map(|vx| {
                let (x, y, z) = (vx.position.x, vx.position.y, -vx.position.z);
                let (rx, rz) = (x * c + z * s, -x * s + z * c);
                let (nx, ny, nz) = (vx.normal.x, vx.normal.y, -vx.normal.z);
                let normal = gl(nx * c + nz * s, ny, -nx * s + nz * c).extend(0.0);
                Vertex { position: gl(rx + pos[0], y + pos[1], rz + pos[2]), normal, ..*vx }
            }));
            // A part with the game's translated shader (the Wizard Lord Phoenix's lava ball, the
            // Plasma Accelerator beam) draws with it, as map parts do.
            if let Some(fx) = self.fx.get(i).and_then(|f| f.as_ref()) {
                let vp = unsafe { get_internal_gl() }.quad_gl.get_projection_matrix() * Mat4::from_scale(vec3(1.0, 1.0, -1.0));
                fx.draw(&Mesh { vertices: scratch.clone(), indices: m.indices.clone(), texture: None }, vp, get_time() as f32);
                continue;
            }
            draw_geometry(scratch,&m.indices,m.texture.as_ref());
        }
    }
}

/// RRBTD6_MESH_INSTANCE_CHECK: real projectile meshes drawn by `draw_at` on the CPU and as GPU
/// instances into one render target, several positions and turns each; prints how many pixels
/// differ (and by how much) per model.
pub async fn verify_mesh_instancing(root: &Path) {
    let target = render_target_ex(512, 288, RenderTargetParams { sample_count: 1, depth: true });
    let mut scratch = Vec::new();
    let mut total = (0usize, 0usize, 0u8);
    for name in ["APMJuggernautProjectile", "APMUltraJuggernautProjectile", "AscendedShadowBombTagsActive", "FlashBomb", "MagusWallOfFire", "Glaive"] {
        let Some(model) = Model::load(&root.join("models").join("projectiles").join(name)).await else {
            eprintln!("mesh-instance-check: {name} not found");
            continue;
        };
        let mut camera = camera([0.0, 0.0], 512.0, 288.0);
        camera.fovy = 60.0;
        camera.render_target = Some(target.clone());
        let mut pixels = Vec::new();
        for instance in [false, true] {
            set_camera(&camera);
            clear_background(BLACK);
            for k in 0..6 {
                let yaw = k as f32 * 1.37 - 2.0;
                let pos = [k as f32 * 9.0 - 22.0, 10.0, (k % 3) as f32 * 8.0 - 8.0];
                model.draw_at_with(pos, yaw, &mut scratch, instance);
            }
            set_default_camera();
            pixels.push(target.texture.get_texture_data().bytes);
        }
        let (mut n, mut lit, mut worst) = (0usize, 0usize, 0u8);
        for (a, b) in pixels[0].chunks_exact(4).zip(pixels[1].chunks_exact(4)) {
            if a[0] != 0 || a[1] != 0 || a[2] != 0 {
                lit += 1;
            }
            if a != b {
                n += 1;
                worst = worst.max(a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0));
            }
        }
        eprintln!("mesh-instance-check: {name}: {n} of {lit} lit pixels differ, largest channel difference {worst}");
        total = (total.0 + n, total.1 + lit, total.2.max(worst));
        next_frame().await;
    }
    eprintln!("mesh-instance-check: total {} of {} pixels differ, largest {}", total.0, total.1, total.2);
}

/// Opt-in real-scene comparison, with a fixed shader clock so animated water
/// cannot mask a rendering difference between the two submission paths.
pub async fn verify_map_batching(root:&Path){
    let target=render_target_ex(512,288,RenderTargetParams{sample_count:1,depth:true});
    let mut cases=0;let mut fingerprint=blake3::Hasher::new();
    for name in ["map_tutorial","map_logs","map_tinkerton","mainmenu"]{
        let Some(mut model)=Model::load(&root.join("models").join(name)).await else{panic!("missing batch audit model {name}")};
        let mut lo=Vec3::splat(f32::INFINITY);let mut hi=Vec3::splat(f32::NEG_INFINITY);
        for v in model.parts.iter().flat_map(|m|m.indices.iter().map(|&i|&m.vertices[i as usize])){lo=lo.min(v.position);hi=hi.max(v.position);}
        let center=(lo+hi)*0.5;let mut camera=camera([0.0,0.0],512.0,288.0);
        camera.position+=center;camera.target+=center;camera.fovy=(hi-lo).length().max(1.0)*1.1;camera.render_target=Some(target.clone());
        for variant in 0..2{
            if variant==1{for (i,hidden) in model.hidden.iter_mut().enumerate(){*hidden|=i%5==0;}}
            let mut pixels=Vec::new();
            for batch in [false,true]{
                set_camera(&camera);clear_background(BLACK);model.draw_inner(batch,1.2345);set_default_camera();
                pixels.push(target.texture.get_texture_data().bytes);
            }
            assert_eq!(pixels[0],pixels[1],"map batch pixels changed: {name}, hidden variant {variant}");
            fingerprint.update(&pixels[0]);
            assert!(pixels[0].chunks_exact(4).any(|p|p[0]!=0||p[1]!=0||p[2]!=0),"audit must draw visible geometry: {name}");cases+=1;
        }
        next_frame().await;
    }
    eprintln!("map-batching-check: {cases} exact real-scene GPU comparisons passed; fingerprint {}",fingerprint.finalize());
}

/// Pixel and ownership audit of immutable maps against streaming submission.
/// Fixed clocks and geometry are used; no readback runs in ordinary play.
pub async fn verify_static_maps(root:&Path){
    assert!(crate::static_map::enabled());
    let marker=Texture2D::from_rgba8(2,2,&[255,50,10,180,255,50,10,180,50,10,255,180,50,10,255,180]);
    let mut cases=0;let mut fingerprint=blake3::Hasher::new();
    for name in ["tutorial","logs","tinkerton","adorastemple"]{
        let before=crate::static_map::live_buffers();
        let mut model=Model::load(&root.join("models").join(format!("map_{name}"))).await.expect("map audit assets");
        let (runs,bytes)=model.gpu_map.as_ref().expect("immutable map cache").resource_sizes();
        assert!(runs>0&&bytes>0);assert_eq!(crate::static_map::live_buffers(),before+runs*2);
        let mut lo=Vec3::splat(f32::INFINITY);let mut hi=Vec3::splat(f32::NEG_INFINITY);
        for v in model.parts.iter().flat_map(|m|m.indices.iter().map(|&i|&m.vertices[i as usize])){lo=lo.min(v.position);hi=hi.max(v.position);}
        let center=(lo+hi)*0.5;let span=(hi-lo).length().max(1.0);
        for (w,h,viewport,hide,samples) in [
            (512,288,None,false,1),(512,288,Some((17,11,471,253)),false,1),
            (256,144,None,false,1),(512,288,None,true,1),(512,288,None,false,4),
        ]{
            for (i,hidden) in model.hidden.iter_mut().enumerate(){*hidden=hide&&i%5==0;}
            let target=render_target_ex(w,h,RenderTargetParams{sample_count:samples,depth:true});
            let mut camera=camera([0.0,0.0],w as f32,h as f32);
            camera.position+=center;camera.target+=center;camera.fovy=span*1.1;camera.render_target=Some(target.clone());camera.viewport=viewport;
            let mut pixels=Vec::new();
            for cached in [false,true]{
                set_camera(&camera);clear_background(Color::from_rgba(17,29,43,255));
                if cached{
                    let stats=model.draw_map_inner(viewport,1.2345).expect("GPU map draw");
                    if !hide{assert_eq!(stats.cached_draws,runs);}
                }else{model.draw_inner(true,1.2345);}
                // Follow with ordinary streaming geometry, including a depth-tested
                // transparent sprite: this catches framebuffer/state/occlusion errors.
                draw_cube(center+vec3(0.0,span*0.05,0.0),Vec3::splat(span*0.07),None,PINK);
                flat_sprite(&marker,center.x,center.y+span*0.1,-center.z,span*0.16,span*0.16,[0.5,0.5],[1.0,0.0]);
                set_default_camera();pixels.push(target.texture.get_texture_data().bytes);
            }
            assert_eq!(pixels[0],pixels[1],"static GPU pixels changed: {name}, {w}x{h}, {viewport:?}, hidden {hide}, MSAA {samples}");
            assert!(pixels[0].chunks_exact(4).any(|p|p!=[17,29,43,255]));
            assert_eq!(crate::static_map::live_buffers(),before+runs*2,"draw must not allocate replacement map buffers");
            fingerprint.update(&pixels[0]);cases+=1;
        }
        eprintln!("static-map-check: {name}, {runs} immutable draws, {bytes} bytes uploaded once");
        drop(model);assert_eq!(crate::static_map::live_buffers(),before,"map buffers must release on unload");
        next_frame().await;
    }
    eprintln!("static-map-check: {cases} exact GPU/state comparisons and unload checks passed; fingerprint {}",fingerprint.finalize());
}

/// A single named part, recentred on its centroid, with its long axis (centroid -> farthest
/// vertex) returned in GL space. Used to fly the hand-held dart mesh as a projectile.
pub fn extract_part(m: &Model, name: &str) -> Option<(Model, Vec3)> {
    let i = m.names.iter().position(|n| n == name)?;
    let p = &m.parts[i];
    let v = &p.vertices;
    let c = v.iter().fold(Vec3::ZERO, |a, x| a + x.position) / v.len() as f32;
    let tip = v.iter().map(|x| x.position - c).max_by(|a, b| a.length().total_cmp(&b.length()))?;
    let verts = v.iter().map(|x| Vertex { position: x.position - c, ..*x }).collect();
    let part = Mesh { vertices: verts, indices: p.indices.clone(), texture: p.texture.clone() };
    Some((Model { parts: vec![part], names: vec![name.into()], paths: vec![String::new()], hidden: vec![false], base_hidden: vec![false], events: vec![None], decor: 0, grads: vec![None], fx: vec![None], transparent_order: Vec::new(),gpu_map:None, blend: vec![0], dynamic: vec![false], gpu_parts: Default::default(), tweens: Vec::new() }, tip.normalize_or_zero()))
}

/// Draws `m` (centred) at GL position `at`, rotating its `axis` onto `dir` (both GL space).
pub fn draw_oriented(m: &Model, axis: Vec3, at: Vec3, dir: Vec3, scale: f32, tint: Option<[u8; 3]>) {
    let q = Quat::from_rotation_arc(axis, dir.normalize_or_zero());
    for p in &m.parts {
        let verts:Vec<_> = p.vertices.iter().map(|x| Vertex { position: at + q * (x.position * scale), color: crate::mod_visual::multiply(x.color.into(), tint).into(), ..*x }).collect();
        draw_geometry(&verts,&p.indices,p.texture.as_ref());
    }
}

/// Half-width of the playable map (`Map.IsPointOnMap`: x within ±150).
#[allow(dead_code)]
pub const PLAY_HALF_WIDTH: f32 = 150.0;

/// The in-game layout for a window (logical pixels), as the game builds it:
/// RatioCanvasScaler.AdjustRefResolution (@0x180850930) sets the CanvasScaler's reference to
/// 3840 x 2600 at ScreenRatio.IsOrOver14x9 (aspect - 14/9 > -0.01), else 3840 x 2880, on Steam
/// (its other test, NKApplication.IsSteam, folds to `return true`; the Epic build took 3840 x 2160
/// there); CanvasScaler Expand scales by the smaller ratio, the canvas covering the window.
/// InGameUIRect.UpdateRect (@0x18084f9c0) sizes a centred UIRect: the canvas height (less the
/// 320 shop bar below 14:9) as a 3:2 map plus the 600-wide shop at 14:9 and wider, scaled down
/// uniformly when wider than the canvas. At 1920 x 1080: 4500 x 2600 units, 1869 px wide and
/// centred (the real game's 25 px side strips). InGameMapRect.UpdateRect gives the map camera
/// the UIRect less the shop. Outside the UIRect the shop's tiled pattern pads.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// Screen px per canvas unit.
    pub scale: f32,
    /// UIRect, map rect (the camera's 3:2 view) and the shop's rect, screen px.
    pub ui: Rect,
    pub map: Rect,
    pub shop: Rect,
    /// Below 14:9: the shop is the bottom bar (ShopMenu4:3).
    pub bottom: bool,
}

/// RatioCanvasScaler's reference resolution for a window (see `layout`).
pub fn reference_resolution(width: f32, height: f32) -> Vec2 {
    let (w, h) = (width.max(1.0), height.max(1.0));
    if w / h - 14.0 / 9.0 > -0.01 { vec2(3840.0, 2600.0) } else { vec2(3840.0, 2880.0) }
}

/// Screen px per canvas unit (CanvasScaler Expand over the reference resolution).
pub fn canvas_scale(width: f32, height: f32) -> f32 {
    let r = reference_resolution(width, height);
    (width.max(1.0) / r.x).min(height.max(1.0) / r.y)
}

pub fn layout(width: f32, height: f32) -> Layout {
    let (w, h) = (width.max(1.0), height.max(1.0));
    let bottom = !(w / h - 14.0 / 9.0 > -0.01);
    let scale = canvas_scale(w, h);
    let (canvas_w, canvas_h) = (w / scale, h / scale);
    // InGameUIRect.UpdateRect: map height x 1.5 plus the shop's width, the bar added below.
    let (bar, side) = if bottom { (320.0, 0.0) } else { (0.0, 600.0) };
    let mut map_h = canvas_h - bar;
    let mut ui_w = map_h * 1.5 + side;
    if canvas_w < ui_w {
        let f = canvas_w / ui_w;
        ui_w *= f;
        map_h *= f;
    }
    let (cw, ch) = (ui_w, bar + map_h);
    let ui = Rect::new((w - cw * scale) * 0.5, (h - ch * scale) * 0.5, cw * scale, ch * scale);
    let (map, shop) = if bottom {
        let bar = 320.0 * scale;
        (Rect::new(ui.x, ui.y, ui.w, ui.h - bar), Rect::new(ui.x, ui.bottom() - bar, ui.w, bar))
    } else {
        let side = 600.0 * scale;
        (Rect::new(ui.x, ui.y, ui.w - side, ui.h), Rect::new(ui.right() - side, ui.y, side, ui.h))
    };
    Layout { scale, ui, map, shop, bottom }
}

/// The rect the map camera renders into (logical pixels): InGameMapRect.UpdateRect
/// (@0x180876090) sets Camera.pixelRect to the map rect's world corners, so the camera's view is
/// the 3:2 map rect itself, centred on the camera target (orthographicSize 100.46 at 3:2 is 301
/// units across: the playable x range, Map.IsPointOnMap's +-150).
pub fn map_frame(width:f32,height:f32)->Rect{
    layout(width, height).map
}

/// Full-window projection surrounding the unchanged native camera composition.
/// Padding is masked after rendering, including when render scale is enabled.
#[allow(dead_code)]
pub fn ortho_half_height(target: [f32; 2], aspect: f32) -> f32 {
    let _=target;
    ORTHO_SIZE * ((16.0/9.0)/aspect.max(0.001)).max(1.0)
}

pub fn camera(target: [f32; 2], viewport_w: f32, viewport_h: f32) -> Camera3D {
    let a = PITCH_DEG.to_radians();
    // Unity forward after pitching down: (0, -sin a, cos a).
    let fwd = gl(0.0, -a.sin(), a.cos());
    let t = gl(target[0], 0.0, target[1]);
    Camera3D {
        // Far back (orthographic: only depth changes) to leave room for MOABs pushed toward
        // the camera by their order (main.rs MOAB_STEP).
        position: t - fwd * 6000.0,
        target: t,
        up: gl(0.0, a.cos(), a.sin()),
        // RRBTD6_ZOOM=k (debug): k times closer.
        fovy: ORTHO_SIZE * 2.0
            / std::env::var("RRBTD6_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0),
        // Unity's Camera.aspect follows its pixelRect: 3:2 unless the UIRect was shrunk (between
        // 14:9 and 4500:2600) while the shop kept its 600 units.
        aspect: Some({
            let f = map_frame(viewport_w, viewport_h);
            f.w / f.h.max(1e-3)
        }),
        projection: Projection::Orthographics,
        z_near: 1.0,
        z_far: 12000.0,
        // The map rect's viewport (map_frame); GL viewports are physical pixels from
        // the bottom left, map_frame logical from the top left (high_dpi).
        viewport: {
            let f = map_frame(viewport_w, viewport_h);
            // (Tests have no window to ask.)
            let k = if cfg!(test) { 1.0 } else { screen_dpi_scale() };
            Some(((f.x * k).round() as i32, ((viewport_h - f.bottom()) * k).round() as i32, (f.w * k).round() as i32, (f.h * k).round() as i32))
        },
        ..Default::default()
    }
}

/// Unity (x, y, z) -> logical screen position. A perspective (mod) camera's point behind the eye
/// goes far off screen.
pub fn to_screen(cam: &Camera3D, p: [f32; 3], vw: f32, vh: f32) -> Vec2 {
    to_screen_m(cam.matrix(), matches!(cam.projection, Projection::Perspective), map_frame(vw, vh), p)
}
pub fn to_screen_m(m: Mat4, perspective: bool, f: Rect, p: [f32; 3]) -> Vec2 {
    let q = gl(p[0], p[1], p[2]);
    if perspective && (m * q.extend(1.0)).w <= 1e-4 { return vec2(-1e5, -1e5); }
    let n = m.project_point3(q);
    vec2(f.x + (n.x + 1.0) / 2.0 * f.w, f.y + (1.0 - n.y) / 2.0 * f.h)
}

/// Mouse position -> Unity ground-plane (x, z), using the inverse camera matrix.
pub fn pick_ground(cam: &Camera3D, mouse: Vec2, vw: f32, vh: f32) -> Option<[f32; 2]> {
    let f = map_frame(vw, vh);
    if !f.contains(mouse){return None;}
    pick_ground_m(cam.matrix(), f, mouse)
}
/// `pick_ground` with the view-projection and frame given. The ground behind the ray's start
/// (a perspective camera looking up) or past the eye box (`mod_camera::BOX_XZ`) is no pick.
pub fn pick_ground_m(m: Mat4, f: Rect, mouse: Vec2) -> Option<[f32; 2]> {
    let ndc = vec2((mouse.x - f.x) / f.w * 2.0 - 1.0, 1.0 - (mouse.y - f.y) / f.h * 2.0);
    let inv = m.inverse();
    let p0 = inv.project_point3(vec3(ndc.x, ndc.y, -1.0));
    let p1 = inv.project_point3(vec3(ndc.x, ndc.y, 1.0));
    let d = p1 - p0;
    if d.y.abs() < 1e-6 {
        return None;
    }
    let t = -p0.y / d.y;
    let h = p0 + d * t;
    let box_ = crate::mod_camera::BOX_XZ;
    if t < 0.0 || !(h.x.abs() <= box_ && h.z.abs() <= box_) { return None; }
    Some([h.x, -h.z])
}

#[cfg(test)]mod framing_tests{
    use super::*;
    #[test]fn resized_map_keeps_native_composition_and_uniform_scale(){
        for (w,h) in [(1600.0,900.0),(800.0,900.0),(2560.0,1080.0),(900.0,1600.0),(1200.0,1100.0),(1440.0,900.0),(1.0,1.0)]{
            let l=layout(w,h);
            // InGameUIRect: centred inside the window, the map rect 3:2 either way.
            assert_eq!(l.bottom,w/h<14.0/9.0-0.01);
            assert!(l.ui.x>=-0.01&&l.ui.y>=-0.01&&l.ui.right()<=w+0.01&&l.ui.bottom()<=h+0.01);
            assert!((l.ui.center()-vec2(w/2.0,h/2.0)).length()<0.001);
            // InGameMapRect: the UIRect less the 600-unit shop (or the 320 bar below 14:9); 3:2
            // unless the UIRect had to shrink.
            if l.bottom {assert!((l.map.w-l.ui.w).abs()<1e-3&&(l.ui.h-l.map.h-320.0*l.scale).abs()<1e-3);}
            else {assert!((l.map.h-l.ui.h).abs()<1e-3&&(l.ui.w-l.map.w-600.0*l.scale).abs()<1e-3);}
            if l.ui.w<w-0.01||l.bottom {assert!((l.map.w/l.map.h-1.5).abs()<1e-4);}
            // The camera renders the map rect itself (Camera.pixelRect).
            let r=map_frame(w,h);
            assert!((r.x-l.map.x).abs()<1e-4&&(r.y-l.map.y).abs()<1e-4&&(r.w-l.map.w).abs()<1e-4&&(r.h-l.map.h).abs()<1e-4);
        }
        assert_eq!(ortho_half_height([0.0,0.0],16.0/9.0),ORTHO_SIZE);
    }
    #[test]fn steam_reference_resolution_at_1080p(){
        // RatioCanvasScaler 3840 x 2600: 0.4154 px per unit; UIRect 4500 x 2600 units centred.
        let l=layout(1920.0,1080.0);
        assert!((l.scale-1080.0/2600.0).abs()<1e-6);
        assert!((l.ui.w-4500.0*l.scale).abs()<1e-3&&(l.ui.h-1080.0).abs()<1e-3);
        assert!((l.ui.x-(1920.0-4500.0*l.scale)/2.0).abs()<1e-3);
        assert!((l.shop.w-600.0*l.scale).abs()<1e-3);
        // 4:3: 3840 x 2880, the map above the 320 bar.
        let l=layout(1024.0,768.0);
        assert!(l.bottom&&(l.ui.w-1024.0).abs()<1e-3&&(l.map.h-2560.0*l.scale).abs()<1e-3);
    }
}

/// A camera-facing textured quad standing on the ground at Unity (x, z).
pub fn billboard(tex: &Texture2D, x: f32, z: f32, lift: f32, w: f32) {
    let a = PITCH_DEG.to_radians();
    let h = w * tex.height() / tex.width();
    let (right, up) = match MOD_VIEW.with(|v| v.get()) { Some(b) => (b.0, b.1), None => (vec3(1.0, 0.0, 0.0), gl(0.0, a.cos(), a.sin())) };
    let base = gl(x, lift, z);
    let (bl, br) = (base - right * (w / 2.0), base + right * (w / 2.0));
    let (tl, tr) = (bl + up * h, br + up * h);
    let v = |p: Vec3, u: f32, vv: f32| Vertex { position: p, uv: vec2(u, vv), color: [255; 4], normal: Vec4::ZERO };
    draw_sprite_geometry(&[v(bl,0.0,1.0),v(br,1.0,1.0),v(tr,1.0,0.0),v(tl,0.0,0.0)],&[0,1,2,0,2,3],Some(tex));
}

/// Batches camera-facing sprites that share a texture into one draw call, keeping submission
/// order (sprites don't write depth, so order is the painter's order). Consecutive sprites with
/// the same texture merge; a texture change or a full buffer flushes.
pub struct SpriteBatch {
    next_shift: [f32; 2],
    next_normal: Vec4,
    tex: Option<Texture2D>,
    verts: Vec<Vertex>,
    idx: Vec<u16>,
    right: Vec3,
    up: Vec3,
    /// Draw calls issued (profiling).
    pub flushes: u32,
}

/// macroquad's default draw call holds 5000 indices: 800 quads = 4800.
const BATCH_QUADS: usize = 800;

impl SpriteBatch {
    pub fn new() -> Self {
        let a = PITCH_DEG.to_radians();
        Self {
            tex: None,
            verts: Vec::with_capacity(BATCH_QUADS * 4),
            idx: Vec::with_capacity(BATCH_QUADS * 6),
            next_shift: [0.0, 0.0],
            next_normal: Vec4::ZERO,
            right: vec3(1.0, 0.0, 0.0),
            up: gl(0.0, a.cos(), a.sin()),
            flushes: 0,
        }
    }

    /// Camera-facing quad of size (w, h) centred at Unity (x, height, z).
    #[allow(clippy::too_many_arguments)]
    /// Moves the next billboard within its own plane (a sprite's trim).
    pub fn shift_next(&mut self, shift: [f32; 2]) {
        self.next_shift = shift;
    }
    /// The billboards' right and up (GL): a mod camera's (`mod_camera::Pose::basis`) or, with
    /// `None`, the stock view's.
    pub fn set_basis(&mut self, basis: Option<(Vec3, Vec3)>) {
        let a = PITCH_DEG.to_radians();
        (self.right, self.up) = basis.unwrap_or((vec3(1.0, 0.0, 0.0), gl(0.0, a.cos(), a.sin())));
    }
    /// The next billboard's `normal` (a mod shader's slot and kind: `mod_shaders`; zero otherwise).
    pub fn normal_next(&mut self, n: Vec4) {
        self.next_normal = n;
    }

    pub fn billboard(&mut self, tex: &Texture2D, x: f32, z: f32, height: f32, w: f32, h: f32, tint: [u8; 4]) {
        self.billboard_uv(tex, [0.0, 0.0, 1.0, 1.0], x, z, height, w, h, tint);
    }

    /// `billboard` showing the [u0, v0, u1, v1] part of `tex` (an atlas entry).
    #[allow(clippy::too_many_arguments)]
    pub fn billboard_uv(&mut self, tex: &Texture2D, uv: [f32; 4], x: f32, z: f32, height: f32, w: f32, h: f32, tint: [u8; 4]) {
        if self.tex.as_ref() != Some(tex) || self.verts.len() >= BATCH_QUADS * 4 {
            self.flush();
            self.tex = Some(tex.clone());
        }
        let c = gl(x, height, z) + self.right * self.next_shift[0] + self.up * self.next_shift[1];
        self.next_shift = [0.0, 0.0];
        let (r, u) = (self.right * (w / 2.0), self.up * (h / 2.0));
        let base = self.verts.len() as u16;
        let normal = std::mem::replace(&mut self.next_normal, Vec4::ZERO);
        let v = |p: Vec3, uu: f32, vv: f32| Vertex { position: p, uv: vec2(uu, vv), color: tint, normal };
        let [u0, v0, u1, v1] = uv;
        self.verts.extend_from_slice(&[v(c - r - u, u0, v1), v(c + r - u, u1, v1), v(c + r + u, u1, v0), v(c - r + u, u0, v0)]);
        self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn flush(&mut self) {
        if self.verts.is_empty() {
            return;
        }
        self.flushes += 1;
        let mesh = Mesh { vertices: std::mem::take(&mut self.verts), indices: std::mem::take(&mut self.idx), texture: self.tex.clone() };
        draw_sprite_mesh(&mesh);
        // Reuse the allocations next frame.
        self.verts = mesh.vertices;
        self.idx = mesh.indices;
        self.verts.clear();
        self.idx.clear();
    }
}

impl Default for SpriteBatch {
    fn default() -> Self {
        Self::new()
    }
}

/// A sprite lying flat at height `y` (projectile SpriteRenderers are rotated 90 degrees about x),
/// its +y axis along the ground direction `dir`.
#[allow(clippy::too_many_arguments)]
pub fn flat_sprite(tex: &Texture2D, x: f32, y: f32, z: f32, w: f32, h: f32, pivot: [f32; 2], dir: [f32; 2]) {
    flat_sprite_tinted(tex, x, y, z, w, h, pivot, dir, [255; 4]);
}

/// Draws until dropped scaled by `k` about `at` (GL space), as a display node's scale (the
/// Effects Scale setting on projectiles); nothing when `k` is 1.
pub struct ScaledAbout(bool);

impl ScaledAbout {
    pub fn new(at: Vec3, k: f32) -> Self {
        if k == 1.0 {
            return Self(false);
        }
        let m = Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(k)) * Mat4::from_translation(-at);
        unsafe { get_internal_gl() }.quad_gl.push_model_matrix(m);
        Self(true)
    }
}

impl Drop for ScaledAbout {
    fn drop(&mut self) {
        if self.0 {
            unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
        }
    }
}

/// `flat_sprite` with a vertex colour (SpriteRenderer.color).
#[allow(clippy::too_many_arguments)]
pub fn flat_sprite_tinted(tex: &Texture2D, x: f32, y: f32, z: f32, w: f32, h: f32, pivot: [f32; 2], dir: [f32; 2], color: [u8; 4]) {
    let fwd = vec2(dir[0], dir[1]).normalize_or_zero();
    let right = vec2(fwd.y, -fwd.x);
    let turn = MOD_VIEW.with(|v| v.get()).map(|b| turned(fwd, b.2));
    let v = |u: f32, vv: f32| {
        let position = match turn {
            Some((r3, f3)) => gl(x, y, z) + r3 * ((u - pivot[0]) * w) + f3 * ((vv - pivot[1]) * h),
            None => { let p = vec2(x, z) + right * ((u - pivot[0]) * w) + fwd * ((vv - pivot[1]) * h); gl(p.x, y, p.y) }
        };
        Vertex { position, uv: vec2(u, 1.0 - vv), color, normal: Vec4::ZERO }
    };
    draw_sprite_geometry(&[v(0.0,0.0),v(1.0,0.0),v(1.0,1.0),v(0.0,1.0)],&[0,1,2,0,2,3],Some(tex));
}

/// Settings > Accessibility > Tower Range Circle (advanced.rs range_circle: 0 Default, 1 High
/// Contrast, 2 Colour Blind, 3 both), set each frame; `range_colours` reads it.
pub static RANGE_STYLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The range display's colours: (rgb, fill alpha, rim alpha), valid or not, from the style's
/// lookup texture (columns 0-3 invalid fill, 4-7 invalid rim, 8-11 valid fill, 12-15 valid rim).
/// VERIFIED-DECOMP (58.2): Scene.UpdateRangeCircle @0x18187af00 runs
/// AccessibilitySettings.CheckRangeCircleMode (None -> Default) and, when rangeCircleMode (+0x3c)
/// changed, loads AccessibilityData.rangeCircleTextures[mode]'s fill and outline as the _MainTex
/// of the RangeProject and RangeProjectOverlay projectors (b__44_0 @0x18187ad20, b__44_1
/// @0x18187ae10); AccessibleRangeCircles.OnAccessibleRangeCircleSelected @0x1808a9ae0 sets the
/// mode. GameData.accessibilityData's rangeCircleTextures (58.2 game_data bundle) gives modes
/// 1-4 fill textures only (no outline): GUIDs 0eba43af.., dff7158d.., 523e009c.., ffa1df54..,
/// which catalog.bin lists in path order as Range.png, RangeHighContrast.png,
/// RangeColourBlind.png, RangeCBHighContrast.png (Assets/Monkeys/Materials, 16x16). Fill and rim
/// sampled as Range.png's (range_disc). RRBTD6_NO_RANGE_STYLE: always Default.
pub fn range_colours(valid: bool) -> ([u8; 3], u8, u8) {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let style = if *OFF.get_or_init(|| std::env::var_os("RRBTD6_NO_RANGE_STYLE").is_some()) { 0 } else { RANGE_STYLE.load(std::sync::atomic::Ordering::Relaxed) };
    match (style, valid) {
        (1, true) => ([255, 255, 255], 189, 225),
        (1, false) => ([0, 0, 0], 255, 255),
        (2, true) => ([126, 255, 255], 109, 130),
        (2, false) => ([255, 34, 0], 105, 130),
        (3, true) => ([126, 255, 255], 201, 241),
        (3, false) => ([255, 34, 0], 194, 240),
        (_, true) => ([0, 59, 99], 51, 77),
        (_, false) => ([255, 9, 8], 89, 128),
    }
}

/// The in-game range display, in `range_colours` (Range.png: valid blue fill a=51, rim a=77;
/// invalid red fill a=89, rim a=128). The rim width is a guess.
pub fn range_disc(x: f32, z: f32, r: f32, valid: bool) {
    let (rgb, fill_a, rim_a) = range_colours(valid);
    let rim_w = 1.2f32.min(r * 0.5);
    let n = 72u16;
    let mut v = Vec::with_capacity(3 * n as usize + 1);
    let vert = |px: f32, pz: f32, a: u8| Vertex {
        position: gl(px, 0.6, pz),
        uv: Vec2::ZERO,
        color: [rgb[0], rgb[1], rgb[2], a],
        normal: Vec4::ZERO,
    };
    v.push(vert(x, z, fill_a));
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        v.push(vert(x + (r - rim_w) * c, z + (r - rim_w) * s, fill_a));
        v.push(vert(x + (r - rim_w) * c, z + (r - rim_w) * s, rim_a));
        v.push(vert(x + r * c, z + r * s, rim_a));
    }
    let mut idx = Vec::with_capacity(9 * n as usize);
    for k in 0..n {
        let (i, j) = (1 + 3 * k, 1 + 3 * ((k + 1) % n));
        idx.extend_from_slice(&[0, i, j]);
        idx.extend_from_slice(&[i + 1, i + 2, j + 2, i + 1, j + 2, j + 1]);
    }
    draw_sprite_mesh(&Mesh { vertices: v, indices: idx, texture: None });
}

/// Flat strip `w` wide at height `y` from `a` (colour `ca`) to `b` (colour `cb`), sim coordinates.
pub fn flat_segment(a: [f32; 2], b: [f32; 2], y: f32, w: f32, ca: Color, cb: Color) {
    let d = vec2(b[0] - a[0], b[1] - a[1]).normalize_or_zero();
    let n = vec2(-d.y, d.x) * (w / 2.0);
    let vert = |p: [f32; 2], s: f32, c: Color| Vertex {
        position: gl(p[0] + n.x * s, y, p[1] + n.y * s),
        uv: Vec2::ZERO,
        color: c.into(),
        normal: Vec4::ZERO,
    };
    let v = [vert(a, -1.0, ca), vert(a, 1.0, ca), vert(b, 1.0, cb), vert(b, -1.0, cb)];
    draw_sprite_geometry(&v,&[0,1,2,0,2,3],None);
}

/// A co-op placement area on the ground (Scene's CoopAreaProject / CoopAreaProjectYours meshes):
/// its convex polygon filled with `fill` (sim coordinates; every division's areas are convex
/// triangles and quads with no holes, so a fan covers them).
pub fn ground_polygon(poly: &[[f32; 2]], y: f32, fill: Color) {
    if poly.len() < 3 {
        return;
    }
    let v: Vec<Vertex> = poly.iter().map(|p| Vertex { position: gl(p[0], y, p[1]), uv: Vec2::ZERO, color: fill.into(), normal: Vec4::ZERO }).collect();
    let idx: Vec<u16> = (1..poly.len() as u16 - 1).flat_map(|i| [0, i, i + 1]).collect();
    draw_sprite_geometry(&v, &idx, None);
}

/// Flat band on the ground from radius `r - w` (colour `inner`) to `r` (colour `outer`).
pub fn ground_band(x: f32, z: f32, r: f32, w: f32, inner: Color, outer: Color) {
    let n = 72u16;
    let (ri, ro) = ((r - w).max(0.0), r);
    let vert = |px: f32, pz: f32, c: Color| Vertex {
        position: gl(px, 0.7, pz),
        uv: Vec2::ZERO,
        color: c.into(),
        normal: Vec4::ZERO,
    };
    let mut v = Vec::with_capacity(2 * n as usize);
    for k in 0..n {
        let (s, c) = (k as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        v.push(vert(x + ri * c, z + ri * s, inner));
        v.push(vert(x + ro * c, z + ro * s, outer));
    }
    let mut idx = Vec::with_capacity(6 * n as usize);
    for k in 0..n {
        let (i, j) = (2 * k, 2 * ((k + 1) % n));
        idx.extend_from_slice(&[i, i + 1, j + 1, i, j + 1, j]);
    }
    draw_sprite_mesh(&Mesh { vertices: v, indices: idx, texture: None });
}

/// PNGs decoded on worker threads (same pixels as loading them one by one).
pub fn decode_batch(paths: &[std::path::PathBuf]) -> Vec<Option<Image>> {
    let t0 = std::time::Instant::now();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(paths.len().max(1));
    let chunk = paths.len().div_ceil(threads.max(1)).max(1);
    let images: Vec<Option<Image>> = std::thread::scope(|sc| {
        let hs: Vec<_> = paths
            .chunks(chunk)
            .map(|ps| sc.spawn(move || ps.iter().map(|p| std::fs::read(p).ok().and_then(|b| Image::from_file_with_format(&b, None).ok())).collect::<Vec<_>>()))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    if std::env::var("RRBTD6_TIMING").is_ok() {
        let big = images.iter().flatten().map(|i| i.width as usize * i.height as usize).max().unwrap_or(0);
        eprintln!("load: decoded {} images (largest {} px) in {:.0} ms", images.len(), big, t0.elapsed().as_secs_f64() * 1e3);
    }
    for (img, path) in images.iter().zip(paths) {
        if img.is_none() {
            eprintln!("missing texture {}", path.display());
        }
    }
    images
}

const UP_FS: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
varying lowp vec4 color;
uniform sampler2D Texture;
uniform vec2 Texel;
void main() {
    // Contrast-adaptive sharpening (AMD CAS / FSR RCAS idea): a negative-lobe cross filter whose
    // strength backs off where the neighbourhood is already high-contrast.
    vec3 c = texture2D(Texture, uv).rgb;
    vec3 a = texture2D(Texture, uv + vec2(0.0, -Texel.y)).rgb;
    vec3 b = texture2D(Texture, uv + vec2(-Texel.x, 0.0)).rgb;
    vec3 d = texture2D(Texture, uv + vec2(Texel.x, 0.0)).rgb;
    vec3 e = texture2D(Texture, uv + vec2(0.0, Texel.y)).rgb;
    vec3 mn = min(c, min(min(a, b), min(d, e)));
    vec3 mx = max(c, max(max(a, b), max(d, e)));
    vec3 amp = sqrt(clamp(min(mn, 1.0 - mx) / max(mx, vec3(1e-4)), 0.0, 1.0));
    vec3 w = -amp / 6.5;
    vec3 o = (c + (a + b + d + e) * w) / (1.0 + 4.0 * w);
    gl_FragColor = vec4(clamp(o, 0.0, 1.0), 1.0);
}"#;

thread_local! {
    static UP_MAT: Material = load_material(
        ShaderSource::Glsl { vertex: sprite_vs(), fragment: UP_FS },
        MaterialParams { uniforms: vec![UniformDesc::new("Texel", UniformType::Float2)], ..Default::default() },
    )
    .expect("upscale shader");
}

/// Draws an offscreen 3D view (render target texture) into the screen rect, optionally sharpened.
pub fn draw_scaled(tex: &Texture2D, w: f32, h: f32, sharpen: bool) {
    let params = DrawTextureParams { dest_size: Some(vec2(w, h)), flip_y: true, ..Default::default() };
    if sharpen {
        UP_MAT.with(|m| {
            m.set_uniform("Texel", vec2(1.0 / tex.width().max(1.0), 1.0 / tex.height().max(1.0)));
            gl_use_material(m);
            draw_texture_ex(tex, 0.0, 0.0, WHITE, params);
            gl_use_default_material();
        });
    } else {
        draw_texture_ex(tex, 0.0, 0.0, WHITE, params);
    }
}

/// The next mip level of an RGBA image: each output texel the mean of a 2x2 block.
/// A big map texture's PNG may be installed only as `<name>.half.png` (its `half_size`, written by
/// tools/assets/pack_storage.py): the image a window of up to 2048 px wide draws, since the full one is
/// then drawn from its `.bct` instead.
pub fn half_variant(png: &std::path::Path) -> std::path::PathBuf {
    if png.exists() { return png.to_path_buf(); }
    let half = png.with_extension("half.png");
    if half.exists() { half } else { png.to_path_buf() }
}

pub fn half_size(img: &Image) -> Image {
    let (w, h) = (img.width as usize / 2, img.height as usize / 2);
    let src = &img.bytes;
    let sw = img.width as usize;
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| src[((2 * y + dy) * sw + 2 * x + dx) * 4 + c] as u32;
                out[(y * w + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
    }
    Image { bytes: out, width: w as u16, height: h as u16 }
}

/// Whether block-compressed textures (`.bct`, tools/assets/export_compressed.py) are used: the
/// GPU takes S3TC (set once on the main thread, read by the decode workers).
static COMPRESSED_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn init_compressed_textures() {
    COMPRESSED_OK.store(macroquad::miniquad::compressed::supported(), std::sync::atomic::Ordering::Relaxed);
}

/// The `.bct` beside a texture PNG, when there is one and it can be used.
pub fn bct_path(png: &std::path::Path) -> Option<std::path::PathBuf> {
    if !COMPRESSED_OK.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let p = png.with_extension("bct");
    crate::packed::exists(&p).then_some(p)
}

/// The size a texture's usable `.bct` holds.
pub fn bct_size(png: &std::path::Path) -> Option<(u32, u32)> {
    let head = crate::packed::read_head(&bct_path(png)?, 20).ok()?;
    if head.len() < 20 { return None; }
    (&head[0..4] == b"RBCT").then(|| (u32::from_le_bytes(head[12..16].try_into().unwrap()), u32::from_le_bytes(head[16..20].try_into().unwrap())))
}

/// The game's own DXT1 / DXT5 data for a texture PNG (`.bct`: its mip chain, top row first like
/// the PNG), uploaded as is: 4-8x less GPU memory than the decoded RGBA. `mip`: with its mip
/// levels (export_compressed.py --mips: the PNG's 2x2 means DXT encoded, as glGenerateMipmap
/// makes them for a PNG; level 0 stays the game's blocks), else level 0 alone.
pub fn upload_bct(png: &std::path::Path, mip: bool) -> Option<Texture2D> {
    let bytes = crate::packed::read(&bct_path(png)?).ok()?;
    let u = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if bytes.get(0..4)? != b"RBCT" || u(4)? != 1 {
        return None;
    }
    let format = match u(8)? {
        1 => macroquad::miniquad::compressed::DXT1_RGB,
        5 => macroquad::miniquad::compressed::DXT5_RGBA,
        _ => return None,
    };
    let (w, h, n) = (u(12)?, u(16)?, u(20)? as usize);
    let mut at = 24 + n * 12;
    let mut levels = Vec::with_capacity(n);
    for k in 0..n {
        let (lw, lh, len) = (u(24 + k * 12)?, u(28 + k * 12)?, u(32 + k * 12)? as usize);
        levels.push((lw, lh, bytes.get(at..at + len)?));
        at += len;
    }
    if !mip {
        levels.truncate(1);
    }
    let _ = (w, h);
    let ctx = unsafe { get_internal_gl() }.quad_context;
    let id = ctx.new_texture_compressed(format, &levels)?;
    let texture = Texture2D::from_owned_miniquad_texture(id);
    if mip && levels.len() > 1 {
        ctx.texture_set_min_filter(id, macroquad::miniquad::FilterMode::Linear, macroquad::miniquad::MipmapFilterMode::Linear);
        ctx.texture_set_mag_filter(id, macroquad::miniquad::FilterMode::Linear);
    }
    Some(texture)
}

/// RRBTD6_BCT_CHECK: every texture with a `.bct` under the models and effects drawn 1:1 (nearest) from its
/// compressed upload and from its PNG, read back and compared.
pub async fn verify_bct(root: &std::path::Path) {
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "bct") {
                out.push(p.with_extension("png"));
            }
        }
    }
    let mut pngs = Vec::new();
    walk(&root.join("models"), &mut pngs);
    walk(&root.join("effects"), &mut pngs);
    let (mut same, mut differ, mut px_differ, mut worst, mut total, mut over_one) = (0, 0, 0usize, 0u8, 0usize, 0usize);
    for png in &pngs {
        let Ok(bytes) = std::fs::read(png) else { continue };
        let Ok(img) = Image::from_file_with_format(&bytes, None) else { continue };
        let Some(c) = upload_bct(png, false) else { continue };
        let p = upload(&img);
        let (w, h) = (img.width as u32, img.height as u32);
        let mut shots = Vec::new();
        for t in [&c, &p] {
            t.set_filter(FilterMode::Nearest);
            let rt = render_target(w, h);
            let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, w as f32, h as f32));
            cam.render_target = Some(rt.clone());
            set_camera(&cam);
            clear_background(Color::from_rgba(0, 0, 0, 0));
            gl_use_default_material();
            draw_texture_ex(t, 0.0, 0.0, WHITE, DrawTextureParams { dest_size: Some(vec2(w as f32, h as f32)), ..Default::default() });
            set_default_camera();
            shots.push(rt.texture.get_texture_data());
        }
        // (DXT1 is opaque: alpha is compared only where the PNG has it.)
        let mut tex_worst = 0u8;
        let n = shots[0].bytes.chunks_exact(4).zip(shots[1].bytes.chunks_exact(4)).filter(|(a, b)| {
            let d = a.iter().zip(b.iter()).take(3).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
            tex_worst = tex_worst.max(d);
            d > 0
        }).count();
        worst = worst.max(tex_worst);
        if tex_worst > 2 {
            over_one += 1;
            if over_one <= 12 {
                eprintln!("bct check: {} differs by up to {tex_worst} ({n} pixels, {w}x{h})", png.display());
            }
        }
        total += (w * h) as usize;
        let out = std::path::PathBuf::from(std::env::var_os("RRBTD6_BCT_CHECK").unwrap_or_default());
        if n > 0 && differ == 0 && out.is_dir() {
            shots[0].export_png(&out.join("bct-compressed.png").to_string_lossy());
            shots[1].export_png(&out.join("bct-png.png").to_string_lossy());
            eprintln!("bct check: first difference {}", png.display());
        }
        if n == 0 { same += 1 } else { differ += 1; px_differ += n }
        next_frame().await;
    }
    eprintln!("bct check: {} textures, {same} identical, {differ} differ ({px_differ} of {total} pixels, largest channel difference {worst}); {over_one} by more than 2", pngs.len());
}

/// Uploads a decoded image as a linearly filtered texture (what `load_texture` gives).
pub fn upload(img: &Image) -> Texture2D {
    let t = Texture2D::from_image(img);
    t.set_filter(FilterMode::Linear);
    t
}

/// Keep ownership managed by macroquad, but transfer large images in bounded row
/// spans. The texture is returned only when every original pixel is uploaded.
pub async fn upload_cooperative(img:&Image,mip:bool)->Texture2D{
    if img.bytes.len()<=1048576{
        let texture=upload(img);if mip{crate::anim::mipmapped(&texture);}return texture;
    }
    let mut budget=crate::load_work::Budget::new();
    let texture=Texture2D::from_rgba8(1,1,&[0,0,0,0]);
    let id=texture.raw_miniquad_id();
    unsafe{get_internal_gl()}.quad_context.texture_resize(id,img.width as u32,img.height as u32,None);
    budget.checkpoint().await;
    let stride=img.width as usize*4;let rows=(1048576/stride.max(1)).max(1);
    for y in (0..img.height as usize).step_by(rows){
        let count=rows.min(img.height as usize-y);
        unsafe{get_internal_gl()}.quad_context.texture_update_part(id,0,y as i32,img.width as i32,count as i32,&img.bytes[y*stride..(y+count)*stride]);
        budget.checkpoint().await;
    }
    texture.set_filter(FilterMode::Linear);
    if mip{budget.checkpoint().await;crate::anim::mipmapped(&texture);budget.checkpoint().await;}
    texture
}

pub async fn verify_cooperative_upload(){
    let (width,height)=(257u16,1025u16);
    let bytes:Vec<_>=(0..width as usize*height as usize*4).map(|i|(i%251) as u8).collect();
    let image=Image{width,height,bytes};let texture=upload_cooperative(&image,false).await;
    assert_eq!(texture.size(),vec2(width as f32,height as f32));
    assert_eq!(texture.get_texture_data().bytes,image.bytes,"chunked GPU upload must preserve every pixel");
    eprintln!("loading upload: multi-chunk GPU pixel check passed");
}

/// `tex` for many files at once: decoded in parallel, uploaded here (GL is single-threaded).
#[allow(dead_code)]
pub fn tex_batch(paths: &[std::path::PathBuf]) -> Vec<Option<Texture2D>> {
    decode_batch(paths).iter().map(|i| i.as_ref().map(upload)).collect()
}

/// Identity of a model texture file: exports copy the same texture into every tier / damage
/// state that uses it (3,377 files, 723 distinct images), named "<Name>_<path id>.png". Same
/// name and size = same image. `mip`: uploaded mipmapped (animated models) or not.
/// Mod files (anything under a `mods` folder, including co-op room downloads) are keyed by their
/// full path instead: mod models all name their texture `texture.png`, so two of the same size
/// would otherwise share one GPU texture.
pub type TexKey = (String, u64, bool);

pub fn tex_key(path: &std::path::Path, mip: bool) -> Option<TexKey> {
    // (A texture whose PNG was left out of the install, because its `.bct` is the one drawn, is keyed by that.)
    let len = match std::fs::metadata(path) {
        Ok(m) => m.len(),
        Err(_) => crate::packed::len(&path.with_extension("bct"))?,
    };
    let name = if path.components().any(|c| c.as_os_str() == "mods") {
        path.to_string_lossy().into_owned()
    } else {
        path.file_name()?.to_string_lossy().into_owned()
    };
    Some((name, len, mip))
}

#[cfg(test)]
mod tex_key_tests {
    #[test]
    fn mod_textures_are_keyed_by_path() {
        let dir = std::env::temp_dir().join(format!("rtd6_texkey_{}", std::process::id()));
        let (a, b, g1, g2) = (dir.join("mods/a/texture.png"), dir.join("mods/b/texture.png"),
                              dir.join("game/x/Foo_1.png"), dir.join("game/y/Foo_1.png"));
        for p in [&a, &b, &g1, &g2] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, [0u8; 202]).unwrap();
        }
        assert_ne!(super::tex_key(&a, false), super::tex_key(&b, false));
        assert_eq!(super::tex_key(&g1, false), super::tex_key(&g2, false));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

thread_local! {
    /// Uploaded model textures by `tex_key`: each image is on the GPU once however many models
    /// use it. Kept for the session (towers and bloons come back; maps aren't cached).
    static TEX_CACHE: std::cell::RefCell<std::collections::HashMap<TexKey, Texture2D>> = Default::default();
}

/// Keys some thread has already claimed for decoding (so duplicates aren't decoded twice).
// false: a staging owner may release this claim; true: uploaded/session-cached.
static CLAIMED: std::sync::Mutex<Option<std::collections::HashMap<TexKey,bool>>> = std::sync::Mutex::new(None);

/// True for the first caller per key: that one decodes it; the others reuse its upload.
pub fn claim_tex(key: &TexKey) -> bool {
    let mut g = CLAIMED.lock().unwrap_or_else(|e| e.into_inner());
    let claims=g.get_or_insert_with(Default::default);
    if claims.contains_key(key){false}else{claims.insert(key.clone(),false);true}
}

pub fn release_decode_claim(key:&TexKey){
    let mut g=CLAIMED.lock().unwrap_or_else(|e|e.into_inner());
    if let Some(claims)=g.as_mut(){if claims.get(key)==Some(&false){claims.remove(key);}}
}

fn mark_uploaded(key:&TexKey){
    CLAIMED.lock().unwrap_or_else(|e|e.into_inner()).get_or_insert_with(Default::default).insert(key.clone(),true);
}

pub fn cached_tex(key: &TexKey) -> Option<Texture2D> {
    TEX_CACHE.with(|c| c.borrow().get(key).cloned())
}

/// The cached texture for `key`, else uploads `img` (or decodes `path` when another caller
/// claimed the decode but hasn't uploaded yet) and caches it.
pub fn cache_tex(key: &TexKey, img: Option<&Image>, path: &std::path::Path) -> Option<Texture2D> {
    if let Some(t) = cached_tex(key) {
        return Some(t);
    }
    let t = match upload_bct(path, key.2) {
        Some(t) => t,
        None => {
            let decoded;
            let img = match img {
                Some(i) => i,
                None => {
                    decoded = Image::from_file_with_format(&std::fs::read(path).ok()?, None).ok()?;
                    &decoded
                }
            };
            let t = upload(img);
            if key.2 {
                crate::anim::mipmapped(&t);
            }
            t
        }
    };
    TEX_CACHE.with(|c| c.borrow_mut().insert(key.clone(), t.clone()));
    mark_uploaded(key);
    Some(t)
}

/// `cache_tex` from the texture's `.bct` alone (None: no usable one).
pub fn cache_tex_bct(key: &TexKey, path: &std::path::Path) -> Option<Texture2D> {
    let t = upload_bct(path, key.2)?;
    TEX_CACHE.with(|c| c.borrow_mut().insert(key.clone(), t.clone()));
    mark_uploaded(key);
    Some(t)
}

pub async fn cache_tex_cooperative(key:&TexKey,img:&Image)->Texture2D{
    if let Some(texture)=cached_tex(key){return texture;}
    let texture=upload_cooperative(img,key.2).await;
    TEX_CACHE.with(|c|c.borrow_mut().insert(key.clone(),texture.clone()));mark_uploaded(key);texture
}

#[cfg(test)]mod atlas_limit_tests{
    use super::*;
    /// A zero-size sprite is left out (its clamp index wrapped), and an atlas taller than a GPU
    /// texture isn't built (its u16 size wrapped, then failed an assert on upload).
    #[test]fn empty_and_oversized_sprites_dont_panic(){
        let empty=Image{bytes:Vec::new(),width:0,height:0};
        let one=Image{bytes:vec![255;4],width:1,height:1};
        let (_,uv)=pack_atlas(&[Some(&empty),Some(&one)]).unwrap();
        assert!(uv[0].is_none()&&uv[1].is_some());
        let tall=Image{bytes:vec![0;2000*4],width:1,height:2000};
        let many:Vec<Option<&Image>>=(0..20000).map(|_|Some(&tall)).collect();
        assert!(pack_atlas(&many).is_none());
    }
}
#[cfg(test)]mod decode_claim_tests{
    use super::*;
    #[test]fn completed_uploads_keep_their_decode_claim_when_a_stage_owner_drops(){
        let key=("__uploaded_prediction_claim".into(),1,true);
        assert!(claim_tex(&key));mark_uploaded(&key);release_decode_claim(&key);
        assert!(!claim_tex(&key),"an uploaded texture must not be decoded again");
    }
}

/// Several sprites packed into one texture so a painter-ordered run of different sprites is
/// still one draw call. Each sprite keeps a 2-texel border copied from its edge texels, so
/// linear filtering at its edges reads what clamp-to-edge on its own texture would: it looks
/// the same as drawing from separate textures.
pub struct Atlas {
    pub tex: Texture2D,
    /// Per input image: [u0, v0, u1, v1] (v0 at the image's top row), or None.
    pub uv: Vec<Option<[f32; 4]>>,
}

const ATLAS_PAD: usize = 2;

pub fn build_atlas(images: &[Option<&Image>]) -> Option<Atlas> {
    let (img, uv) = pack_atlas(images)?;
    Some(Atlas { tex: upload(&img), uv })
}

/// The atlas image and UV rects (see `Atlas`).
pub fn pack_atlas(images: &[Option<&Image>]) -> Option<(Image, Vec<Option<[f32; 4]>>)> {
    let pad = ATLAS_PAD;
    let widest = images.iter().flatten().map(|i| i.width as usize + 2 * pad).max()?;
    let width = widest.max(2048);
    // Shelf packing, tallest first.
    // (An empty image has no pixel to clamp to: left out, drawn on its own.)
    let mut order: Vec<usize> = (0..images.len()).filter(|&i| images[i].is_some_and(|im| im.width > 0 && im.height > 0)).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(images[i].unwrap().height));
    let mut spots = vec![None; images.len()];
    let (mut x, mut y, mut shelf) = (0usize, 0usize, 0usize);
    for &i in &order {
        let im = images[i].unwrap();
        let (w, h) = (im.width as usize + 2 * pad, im.height as usize + 2 * pad);
        if x + w > width {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        spots[i] = Some((x, y));
        x += w;
        shelf = shelf.max(h);
    }
    let height = y + shelf;
    // Larger than a GPU texture can be (and than u16 sizes hold): no atlas, each sprite is drawn
    // from its own texture.
    if width > 16384 || height > 16384 {
        eprintln!("sprite atlas: {width}x{height} is too large; sprites drawn separately");
        return None;
    }
    let mut bytes = vec![0u8; width * height * 4];
    for (i, spot) in spots.iter().enumerate() {
        let (Some((ox, oy)), Some(im)) = (spot, images[i]) else { continue };
        if im.bytes.len() < im.width as usize * im.height as usize * 4 { continue; }
        let (w, h) = (im.width as usize, im.height as usize);
        for yy in 0..h + 2 * pad {
            let sy = yy.saturating_sub(pad).min(h - 1);
            for xx in 0..w + 2 * pad {
                let sx = xx.saturating_sub(pad).min(w - 1);
                let s = (sy * w + sx) * 4;
                let d = ((oy + yy) * width + ox + xx) * 4;
                bytes[d..d + 4].copy_from_slice(&im.bytes[s..s + 4]);
            }
        }
    }
    let uv = spots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let ((ox, oy), im) = (s.as_ref()?, images[i]?);
            let (x0, y0) = (ox + pad, oy + pad);
            Some([
                x0 as f32 / width as f32,
                y0 as f32 / height as f32,
                (x0 + im.width as usize) as f32 / width as f32,
                (y0 + im.height as usize) as f32 / height as f32,
            ])
        })
        .collect();
    Some((Image { bytes, width: width as u16, height: height as u16 }, uv))
}

#[cfg(test)]
mod atlas_tests {
    use super::*;

    /// Bilinear sample with clamp-to-edge, as the GPU filters a Linear texture.
    fn sample(img: &Image, u: f32, v: f32) -> [f32; 4] {
        let (w, h) = (img.width as i32, img.height as i32);
        let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let px = |xi: i32, yi: i32| {
            let (xi, yi) = (xi.clamp(0, w - 1), yi.clamp(0, h - 1));
            let o = ((yi * w + xi) * 4) as usize;
            [0, 1, 2, 3].map(|c| img.bytes[o + c] as f32)
        };
        let (a, b, c, d) = (px(x0 as i32, y0 as i32), px(x0 as i32 + 1, y0 as i32), px(x0 as i32, y0 as i32 + 1), px(x0 as i32 + 1, y0 as i32 + 1));
        [0, 1, 2, 3].map(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    }

    /// Every sprite samples the same from the atlas as from its own texture, edges included.
    #[test]
    fn atlas_samples_match() {
        let mut seed = 12345u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        let imgs: Vec<Image> = (0..40)
            .map(|_| {
                let (w, h) = (3 + rnd() % 90, 3 + rnd() % 120);
                let bytes = (0..w * h * 4).map(|_| (rnd() & 255) as u8).collect();
                Image { bytes, width: w as u16, height: h as u16 }
            })
            .collect();
        let refs: Vec<Option<&Image>> = imgs.iter().map(Some).collect();
        let (atlas, uv) = pack_atlas(&refs).unwrap();
        for (img, uv) in imgs.iter().zip(&uv) {
            let [u0, v0, u1, v1] = uv.unwrap();
            for k in 0..=40 {
                for j in 0..=40 {
                    let (s, t) = (k as f32 / 40.0, j as f32 / 40.0);
                    let a = sample(img, s, t);
                    let b = sample(&atlas, u0 + (u1 - u0) * s, v0 + (v1 - v0) * t);
                    for c in 0..4 {
                        assert!((a[c] - b[c]).abs() < 0.6, "{a:?} vs {b:?} at {s},{t}");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tween_tests {
    use super::*;
    /// The Exploding Pineapple's tweens: once its 0.7 s animations end it has turned a whole turn
    /// (no net rotation) and stands at 0.593 of its exported size. Skipped without the assets.
    #[test]
    fn pineapple_ends_shrunk_and_upright() {
        let dir = crate::root().join("models/projectiles/Pineapple");
        if !dir.join("tweens.json").exists() {
            eprintln!("skipped");
            return;
        }
        let tw = load_tweens(&dir, &[0]);
        assert_eq!(tw.len(), 2, "container and pineapple");
        let m = tw.iter().fold(Mat4::IDENTITY, |acc, t| t.matrix(1.0) * acc);
        let lin = Mat3::from_mat4(m);
        let k = lin.determinant().cbrt();
        assert!((k - 0.593).abs() < 0.002, "scale {k}");
        let off = (lin - Mat3::from_diagonal(Vec3::splat(k))).to_cols_array().iter().map(|x| x.abs()).fold(0.0f32, f32::max);
        assert!(off < 1e-3, "no net rotation: {lin:?}");
        // Halfway through, it is turning (not the end pose).
        let h = tw.iter().fold(Mat4::IDENTITY, |acc, t| t.matrix(0.35) * acc);
        assert!((Mat3::from_mat4(h) - Mat3::from_mat4(m)).to_cols_array().iter().any(|x| x.abs() > 0.05));
    }

    #[test]
    fn curve_hermite_hits_its_keys_and_holds_outside() {
        let c = Curve(vec![[0.0, 1.0, 0.0, 0.0], [1.0, 3.0, 0.0, 0.0]]);
        assert_eq!(c.eval(-1.0), 1.0);
        assert_eq!(c.eval(0.0), 1.0);
        assert_eq!(c.eval(1.0), 3.0);
        assert_eq!(c.eval(2.0), 3.0);
        assert!((c.eval(0.5) - 2.0).abs() < 1e-6, "flat slopes: smoothstep midpoint");
    }
}

#[cfg(test)]
mod half_size_tests {
    use super::*;
    /// The `.half.png` files tools/assets/pack_storage.py writes are made with the same box filter:
    /// the expected bytes come from its numpy version on the same input.
    #[test]
    fn half_size_matches_the_packers_box_filter() {
        let bytes = vec![139u8, 74, 229, 241, 169, 65, 6, 160, 149, 106, 38, 175, 188, 205, 175, 229,
                         98, 249, 10, 148, 95, 86, 147, 198, 66, 39, 106, 213, 171, 45, 167, 57];
        let out = half_size(&Image { bytes, width: 4, height: 2 });
        assert_eq!((out.width, out.height), (2, 1));
        assert_eq!(out.bytes, vec![125u8, 119, 98, 187, 144, 99, 122, 169]);
    }
    #[test]
    fn half_variant_prefers_the_full_png_and_falls_back_to_half() {
        let d = std::env::temp_dir().join(format!("rrbtd6_half_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("t.png");
        assert_eq!(half_variant(&p), p);
        std::fs::write(d.join("t.half.png"), b"x").unwrap();
        assert_eq!(half_variant(&p), d.join("t.half.png"));
        std::fs::write(&p, b"y").unwrap();
        assert_eq!(half_variant(&p), p);
        let _ = std::fs::remove_dir_all(&d);
    }
}

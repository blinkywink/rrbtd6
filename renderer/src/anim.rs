//! Animated tower models.
//!
//! Data comes from tools/assets/export_animated.py: every Animator clip is
//! baked to per-frame vertex positions + normals (Unity prefab space), so the
//! runtime only interpolates frames.
//!
//! Shading follows the game's shaders (DXBC disassembled with d3dcompiler's
//! D3DDisassemble): the monkey materials (`Shader Graphs/GrayscaleShader`,
//! `NinjaKiwi/BTD6/LitMonkey`) are unlit, colour = mipmapped texture sample (saturation 1).
//! Outlines are the URP "Tower Outlines" RenderObjects pass (LightMode "Outline", every layer, no
//! override material), which only `NinjaKiwi/SimpleUnlitOutline` has: each vertex moves in the
//! view plane by normalize(viewNormal).xy * 0.7 * vertex colour alpha * `_OutlineColor.a` (white
//! without colours; `_Outline` is read by no pass) and is filled with `_OutlineColor`, stencil-tested
//! so it never covers the model itself (only the silhouette shows). outline.bin has each vertex's
//! width and colour (export_animated.py).

use crate::render3d::gl;
use macroquad::models::Vertex;
use macroquad::prelude::*;
use macroquad::miniquad::{Comparison, CullFace, PipelineParams};
use std::path::Path;

/// The model programs with their mod-shader markers (`mod_shaders`, the `models` target, fragment
/// hooks only); drawn stock as `toon_vs()` / `toon_fs()`, the text without the marker lines.
pub(crate) const TOON_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec2 uv;
varying lowp vec4 color;
varying mediump vec3 n;
uniform mat4 Model;
uniform mat4 Projection;
// @rtd6-hook decl
void main() {
    gl_Position = Projection * Model * vec4(position, 1);
    color = color0 / 255.0;
    uv = texcoord;
    n = normal.xyz;
    // @rtd6-hook vertex_out
}"#;

pub(crate) const TOON_FS: &str = r#"#version 100
precision mediump float;
varying lowp vec2 uv;
varying lowp vec4 color;
varying mediump vec3 n;
uniform sampler2D Texture;
// @rtd6-hook decl
void main() {
    gl_FragColor = vec4(texture2D(Texture, uv).rgb * color.rgb, 1.0);
    // @rtd6-hook fragment_color gl_FragColor
}"#;
pub(crate) fn toon_vs() -> &'static str {
    static S: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    S.get_or_init(|| crate::mod_shaders::stock(TOON_VS, crate::mod_shaders::Stage::Vertex))
}
pub(crate) fn toon_fs() -> &'static str {
    static S: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    S.get_or_init(|| crate::mod_shaders::stock(TOON_FS, crate::mod_shaders::Stage::Fragment))
}

/// The body material's pipeline for cull `c` (0 none, 1 front, 2 back; `Shaders`' order), shared
/// with the `models` target's overrides.
pub(crate) fn unlit_params(c: usize) -> MaterialParams {
    let cull_face = [CullFace::Nothing, CullFace::Front, CullFace::Back][c.min(2)];
    MaterialParams {
        pipeline_params: PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, cull_face, ..Default::default() },
        ..Default::default()
    }
}

const OUTLINE_VS: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec4 color;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 Forward;
void main() {
    // Clip-space xy offset P_diag * n_view.xy (no w) == a view-plane offset of n_view.xy.
    // normal.w carries 0.7 * _Outline (world units).
    vec3 n = normalize(normal.xyz);
    vec3 side = n - dot(n, Forward) * Forward;
    gl_Position = Projection * Model * vec4(position + side * normal.w, 1);
    color = color0 / 255.0;
}"#;

pub(crate) const OUTLINE_FS: &str = r#"#version 100
precision mediump float;
varying lowp vec4 color;
void main() { gl_FragColor = vec4(color.rgb, 1.0); }"#;

pub struct Shaders {
    pub unlit: Material,
    pub outline: Material,
    /// `unlit` / `outline` culling what the game's `Cull Front` / `Cull Back` does (`cull_face`).
    culled: [(Material, Material); 2],
    /// Camera forward (world, normalized); set each frame before drawing.
    pub forward: Vec3,
}

impl Shaders {
    pub fn new() -> Self {
        let unlit = |cull_face| load_material(
            ShaderSource::Glsl { vertex: toon_vs(), fragment: toon_fs() },
            unlit_params(match cull_face { CullFace::Front => 1, CullFace::Back => 2, _ => 0 }),
        )
        .expect("unlit shader");
        // Drawn before the model without writing depth: the model then covers it, which leaves
        // only the silhouette band (the game's stencil test).
        let outline = |cull_face| load_material(
            ShaderSource::Glsl { vertex: OUTLINE_VS, fragment: OUTLINE_FS },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    depth_write: false,
                    cull_face,
                    ..Default::default()
                },
                uniforms: vec![UniformDesc::new("Forward", UniformType::Float3)],
                ..Default::default()
            },
        )
        .expect("outline shader");
        Self {
            unlit: unlit(CullFace::Nothing),
            outline: outline(CullFace::Nothing),
            culled: [CullFace::Front, CullFace::Back].map(|c| (unlit(c), outline(c))),
            forward: vec3(0.0, -1.0, 0.0),
        }
    }

    /// The body and outline materials for a part's cull.
    fn for_cull(&self, cull: CullFace) -> (&Material, &Material) {
        match cull {
            CullFace::Front => (&self.culled[0].0, &self.culled[0].1),
            CullFace::Back => (&self.culled[1].0, &self.culled[1].1),
            CullFace::Nothing => (&self.unlit, &self.outline),
        }
    }
}

/// The pipeline cull for a part's meta "cull": its shader's ShaderLab Cull (0 Off, 1 Front,
/// 2 Back; tools/assets/export_model.shader_cull), both passes (body and outline) alike. The
/// exported triangles wind the other way from OpenGL's front faces as drawn here: culling
/// OpenGL's back faces turns the models inside out, culling its front ones gives the game's
/// look (checked on Apex Plasma Master's HandLvl2, whose inverted magenta hull must lose its
/// near side). A part without it (or with passes that differ) is drawn double-sided.
fn cull_face(cull: &serde_json::Value) -> CullFace {
    match cull.as_u64() {
        Some(1) => CullFace::Back,
        Some(2) => CullFace::Front,
        _ => CullFace::Nothing,
    }
}

/// Generates mipmaps and sets trilinear filtering (Unity's default for model textures).
pub fn mipmapped(tex: &Texture2D) {
    use macroquad::miniquad::{FilterMode as MqFilter, MipmapFilterMode};
    let ctx = unsafe { get_internal_gl() }.quad_context;
    let id = tex.raw_miniquad_id();
    ctx.texture_generate_mipmaps(id);
    ctx.texture_set_min_filter(id, MqFilter::Linear, MipmapFilterMode::Linear);
    ctx.texture_set_mag_filter(id, MqFilter::Linear);
}

/// Tower.show for "play the placement clip" (game.rs sets it when a tower is placed).
pub const PLACE_CLIP: &str = "@place";
/// Tower.show for "play the upgrade clip" (set on an upgrade or hero level).
pub const UPGRADE_CLIP: &str = "@upgrade";

pub struct Clip {
    pub name: String,
    pub frames: usize,
    pub fps: f32,
    pub looping: bool,
    pub offset: usize,
    pub duration: f32,
    /// MonkeyAnimationController.placementConfigs' clip (meta role "place": Fall, the drop in).
    pub place: bool,
    /// Its other state lists: "attack_idle" (attackIdleConfigs), "idle_variant" (IdleVariants,
    /// picked by `weight`), "upgrade".
    pub role: String,
    pub weight: f32,
}

/// MonkeyAnimationController.attackReadyIdleSustain (.ctor: 2.0): seconds AttackIdle plays after
/// an attack.
const ATTACK_IDLE_SUSTAIN: f32 = 2.0;
/// The idle loop's weight in idleSelector (VERIFIED-DECOMP MonkeyAnimationController.Awake
/// @0x181525850: idleSelector.Add(0, the f32 at 0x183e4fc30 = 1.0), then each IdleVariant with its
/// variantWeight, 0.08 for the Dart Monkey's Look / Scratch).
const IDLE_WEIGHT: f32 = 1.0;

struct Part<T = Texture2D> {
    voff: usize,
    vcount: usize,
    uv: Vec<Vec2>,
    /// The part's triangles in draw calls macroquad takes whole: one draw is clamped to its
    /// batch capacities (5,000 indices, configured vertex capacity); larger meshes were once silently
    /// dropped (staffs, arms, whole bodies of the larger tiers). Per chunk: the part vertices
    /// it uses (empty = all of them, in order) and its indices into that list.
    chunks: Vec<(Vec<u16>, std::sync::Arc<[u16]>)>,
    tex: Option<T>,
    outline: f32,
    outline_color: [u8; 4],
    /// Per-vertex outline (outline.bin): colour and width (material `_Outline` units). Baked
    /// "Flat_" meshes keep it in their vertex colours instead of the material.
    vout: Vec<([u8; 4], f32)>,
    /// Eyelid mesh: hidden except while blinking (the prefab's DartBlink behaviour
    /// toggles this renderer; it is not meant to be visible all the time).
    blink_only: bool,
    /// Which faces the part's shader culls (`cull_face`).
    cull: CullFace,
    /// A material drawn with the game's translated shader (meta "shader_file": Apex Plasma
    /// Master's lightning flipbook): the model dir and the part's meta, made into an Fx at upload.
    fx_spec: Option<std::sync::Arc<(std::path::PathBuf, serde_json::Value)>>,
    /// RotateDisplayModel (spin.json, tools/assets/export_spin.py): (rotationsPerSecond,
    /// startingRotation) of a part the game turns in code about the vertical (helicopter rotors,
    /// Etienne's drone fans).
    spin: Option<(f32, f32)>,
}

/// Game time for spinning parts (`Part::spin`): seconds, at game speed, paused behind menus (the
/// game's Time.deltaTime). Set each frame by main.rs.
static SPIN_CLOCK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_spin_clock(t: f32) {
    SPIN_CLOCK.store(t.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The prefab's ground shadow (`RadialShadow` SpriteRenderer, MonkeyRadialShadow sprite).
struct Shadow<T = Texture2D> {
    tex: T,
    size: f32,
    pos: [f32; 2],
}

pub struct AnimModel {
    shadow: Option<Shadow<std::rc::Rc<Texture2D>>>,
    parts: Vec<Part>,
    /// Per part: its translated-shader material (`Part::fx_spec`), drawn by `draw_fx` after the
    /// towers instead of with the unlit shader.
    fx: Vec<Option<std::rc::Rc<crate::fx::Fx>>>,
    clips: Vec<Clip>,
    nverts: usize,
    frames: std::sync::Arc<Frames>,
    attach: Option<std::sync::Arc<Attach>>,
    /// MonkeyAnimationController.animationStates' clip names in order (states.json,
    /// export_anim_states.py): Weapon.SetAnimation's state n plays states[n].
    states: Vec<Option<String>>,
    /// [priority, interruptibleBehaviour, looping] per state (state_flags.json, same order).
    state_flags: Vec<[i32; 3]>,
    /// A projectile display's Animator timeline (meta "timeline", export_animated.py
    /// RRBTD6_ANIM_TIMELINE): what it plays by itself from when it is made.
    timeline: Option<Timeline>,
    legacy_scratch:Option<(Vec<Vertex>,Vec<Vertex>)>,
    /// Set before a draw: (pitch, roll, scale) applied in the model's own space before its yaw
    /// (nose up about x, roll about its forward z, left wing down for positive roll).
    pub tilt: Option<(f32, f32, f32)>,
    /// Set before a draw: mirrored in its own x (FlipFollowPath.Flip with flipTowerDisplayX,
    /// VERIFIED-DECOMP @0x180c81de0: the display's x scale negated). Culled parts swap sides.
    pub mirror_x: bool,
    /// An Animator crossfade for the next draw: (clip, seconds, weight) blended over the drawn
    /// clip's pose (vertex positions and normals lerped by weight). Taken by `meshes`.
    pub blend: Option<(usize, f32, f32)>,
}

pub struct PosedMesh{
    pub vertices:Vec<Vertex>,
    pub indices:std::sync::Arc<[u16]>,
    pub texture:Option<Texture2D>,
    /// Its part's cull (`cull_face`).
    pub cull:CullFace,
}

const POSE_POOL_BYTES:usize=4*1024*1024;
fn pose_reuse_enabled()->bool{
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(||std::env::var_os("RRBTD6_NO_POSE_REUSE").is_none())
}
#[derive(Default)]struct PosePool{buffers:Vec<Vec<Vec<Vertex>>>,bytes:usize,entries:usize}
thread_local!{static POSE_POOL:std::cell::RefCell<PosePool>=Default::default();}
fn take_pose_vertices(count:usize)->Vec<Vertex>{
    let capacity=count.div_ceil(32)*32;
    if capacity*std::mem::size_of::<Vertex>()>POSE_POOL_BYTES{return Vec::with_capacity(count);}
    POSE_POOL.with(|pool|{let mut pool=pool.borrow_mut();
        if let Some(v)=pool.buffers.get_mut(capacity/32).and_then(Vec::pop){
            pool.bytes-=v.capacity()*std::mem::size_of::<Vertex>();pool.entries-=1;v
        }else{Vec::with_capacity(capacity)}
    })
}
fn recycle_pose_vertices(mut vertices:Vec<Vertex>){
    if !pose_reuse_enabled(){return;}
    vertices.clear();let bytes=vertices.capacity()*std::mem::size_of::<Vertex>();
    if bytes==0||bytes>POSE_POOL_BYTES||vertices.capacity()%32!=0{return;}
    let _=POSE_POOL.try_with(|pool|{let mut pool=pool.borrow_mut();
        if pool.entries<256&&pool.bytes+bytes<=POSE_POOL_BYTES{
            let bucket=vertices.capacity()/32;if pool.buffers.len()<=bucket{pool.buffers.resize_with(bucket+1,Vec::new);}
            pool.bytes+=bytes;pool.entries+=1;pool.buffers[bucket].push(vertices);
        }
    });
}
impl Drop for PosedMesh{fn drop(&mut self){recycle_pose_vertices(std::mem::take(&mut self.vertices));}}

// Tower exports repeat a few shadow images across many tiers. Key decoded
// pixels (including dimensions), and never keep an upload alive without a model.
thread_local!{static SHADOW_TEXTURES:std::cell::RefCell<std::collections::HashMap<blake3::Hash,std::rc::Weak<Texture2D>>>=Default::default();}
fn share_shadows()->bool{
    static SHARED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *SHARED.get_or_init(||std::env::var_os("RRBTD6_NO_SHARED_SHADOWS").is_none())
}
fn shadow_key(img:&Image)->blake3::Hash{
    let mut h=blake3::Hasher::new();h.update(&img.width.to_le_bytes());h.update(&img.height.to_le_bytes());h.update(&img.bytes);h.finalize()
}
fn cached_shadow(key:&blake3::Hash)->Option<std::rc::Rc<Texture2D>>{
    SHADOW_TEXTURES.with(|c|c.borrow().get(key).and_then(std::rc::Weak::upgrade))
}
fn retain_shadow(key:blake3::Hash,texture:Texture2D)->std::rc::Rc<Texture2D>{
    let texture=std::rc::Rc::new(texture);
    SHADOW_TEXTURES.with(|c|{let mut c=c.borrow_mut();c.retain(|_,v|v.strong_count()>0);c.insert(key,std::rc::Rc::downgrade(&texture));});texture
}
fn upload_shadow(img:&Image)->std::rc::Rc<Texture2D>{
    let key=share_shadows().then(||shadow_key(img));
    if let Some(t)=key.as_ref().and_then(cached_shadow){return t;}
    let t=Texture2D::from_image(img);mipmapped(&t);
    match key{Some(key)=>retain_shadow(key,t),None=>std::rc::Rc::new(t)}
}
async fn upload_shadow_cooperative(img:&Image)->std::rc::Rc<Texture2D>{
    let key=share_shadows().then(||shadow_key(img));
    if let Some(t)=key.as_ref().and_then(cached_shadow){return t;}
    let t=crate::render3d::upload_cooperative(img,true).await;
    match key{Some(key)=>retain_shadow(key,t),None=>std::rc::Rc::new(t)}
}

/// Real-asset GPU/lifetime audit. Only runs on explicit request; ordinary loading
/// performs no readbacks. The resource tally represents base + final-path tiers,
/// not every exported model being resident in normal play.
pub async fn verify_shadow_sharing(root:&Path){
    use std::rc::Rc;
    assert!(share_shadows(),"run the audit with sharing enabled");
    let image=Image::from_file_with_format(&std::fs::read(root.join("models/DartMonkey/shadow.png")).unwrap(),None).unwrap();
    let shared=upload_shadow(&image);
    let cooperative=upload_shadow_cooperative(&image).await;
    assert!(Rc::ptr_eq(&shared,&cooperative));
    let original=Texture2D::from_image(&image);mipmapped(&original);
    assert_eq!(original.get_texture_data().bytes,shared.get_texture_data().bytes);
    let target=render_target(256,256);
    let mut camera=Camera2D::from_display_rect(Rect::new(0.0,0.0,256.0,256.0));camera.render_target=Some(target.clone());
    for size in [19.0,67.0,220.0]{
        let mut pixels=Vec::new();
        for tex in [&original,shared.as_ref()]{
            set_camera(&camera);clear_background(BLUE);
            draw_texture_ex(tex,13.0,17.0,WHITE,DrawTextureParams{dest_size:Some(vec2(size,size)),..Default::default()});
            set_default_camera();pixels.push(target.texture.get_texture_data().bytes);
        }
        assert_eq!(pixels[0],pixels[1],"shadow mip sampling changed at {size}");
        assert!(pixels[0].chunks_exact(4).any(|p|p!=[0,0,255,255]),"shadow must draw visible pixels");
    }
    let unique=Image::gen_image_color(7,9,Color::from_rgba(17,53,91,173));
    let key=shadow_key(&unique);let owned=upload_shadow(&unique);
    assert!(!Rc::ptr_eq(&owned,&shared));let weak=Rc::downgrade(&owned);
    drop(owned);assert!(weak.upgrade().is_none());assert!(cached_shadow(&key).is_none());
    let mut held=Vec::new();let mut unique=std::collections::HashMap::new();let mut before=0usize;
    for entry in std::fs::read_dir(root.join("models")).unwrap().flatten(){
        let dir=entry.path();let index=dir.join("tiers/index.json");
        let Ok(bytes)=std::fs::read(index)else{continue};
        let index:serde_json::Value=serde_json::from_slice(&bytes).unwrap();
        for tier in ["000","500","050","005"]{
            let Some(name)=index[tier].as_str()else{continue};
            let path=dir.join("tiers").join(name).join("shadow.png");
            let Ok(bytes)=std::fs::read(path)else{continue};
            let image=Image::from_file_with_format(&bytes,None).unwrap();
            let mut w=image.width as usize;let mut h=image.height as usize;let mut size=0;
            loop{size+=w*h*4;if w==1&&h==1{break;}w=(w/2).max(1);h=(h/2).max(1);}
            before+=size;let texture=upload_shadow_cooperative(&image).await;
            let key=shadow_key(&image);
            if let Some((old,_))=unique.get(&key){assert!(Rc::ptr_eq(old,&texture));}
            else{unique.insert(key,(texture.clone(),size));}
            held.push(texture);
        }
    }
    let after:usize=unique.values().map(|(_,size)|size).sum();
    eprintln!("shadow sharing: pixel/mip sampling and weak lifetime checks passed; base/final-tier shadow workload: {} uploads -> {}, {} -> {} mipmapped RGBA bytes (resource sizes, not measured process RAM)",held.len(),unique.len(),before,after);
}

/// An `AnimModel` read and decoded but not yet on the GPU: built on any thread
/// (`AnimModel::stage`), uploaded on the render thread (`AnimModel::from_staged`).
pub struct Staged {
    shadow: Option<Shadow<Image>>,
    parts: Vec<Part<StagedTex>>,
    clips: Vec<Clip>,
    nverts: usize,
    frames: std::sync::Arc<Frames>,
    attach: Option<std::sync::Arc<Attach>>,
    states: Vec<Option<String>>,
    state_flags: Vec<[i32; 3]>,
    timeline: Option<Timeline>,
}

/// A projectile display's Animator, as export_model.state_chain follows it: from the controller's
/// default state along the exit-time transitions without a condition. The states before the last,
/// crossfades included, are baked as one clip (`intro`, "_Timeline"); the last state's clip
/// (`last`) then plays from `offset` seconds into it at `entry`, at the state's `speed`, looping
/// or held at its end as the clip does. `random_start`: a PlayableAnimatorSimple's randomStartTime.
#[derive(Clone, Debug)]
pub struct Timeline {
    intro: Option<usize>,
    last: usize,
    entry: f32,
    offset: f32,
    speed: f32,
    random_start: bool,
}

impl Timeline {
    /// (clip, its time) `age` seconds after the display was made; `intro` / `last`: those clips'
    /// durations (the meshes clamp or wrap the time as the clip does).
    fn at(&self, intro: Option<f32>, last: f32, age: f32, phase: f32) -> (usize, f32) {
        if let (Some(i), Some(d)) = (self.intro, intro) {
            if age < d {
                return (i, age.max(0.0));
            }
        }
        let start = if self.random_start { phase * last } else { 0.0 };
        (self.last, start + self.offset + (age - self.entry) * self.speed)
    }
}

#[cfg(test)]
mod timeline_tests {
    use super::Timeline;

    #[test]
    fn intro_then_the_last_state_from_its_entry() {
        // Coffin Drop: Drop (2.6 s) -> Idle (loop) at its exit time 1, no crossfade.
        let tl = Timeline { intro: Some(1), last: 0, entry: 2.6, offset: 0.0, speed: 1.0, random_start: false };
        assert_eq!(tl.at(Some(2.6), 0.8667, 0.0, 0.0), (1, 0.0));
        assert_eq!(tl.at(Some(2.6), 0.8667, 1.3, 0.0), (1, 1.3));
        let (c, t) = tl.at(Some(2.6), 0.8667, 3.0, 0.0);
        assert_eq!(c, 0);
        assert!((t - 0.4).abs() < 1e-5);
        // Camo Trap: the intro covers the 0.25 s crossfade; Idle is already 0.25 s in when it ends.
        let tl = Timeline { intro: Some(1), last: 0, entry: 0.25, offset: 0.0, speed: 1.0, random_start: false };
        let (c, t) = tl.at(Some(0.5), 0.6667, 0.5, 0.0);
        assert_eq!(c, 0);
        assert!((t - 0.25).abs() < 1e-6);
        // Megalodon: one state at speed 2; MOAB Mine: a random start.
        let tl = Timeline { intro: None, last: 0, entry: 0.0, offset: 0.0, speed: 2.0, random_start: false };
        assert_eq!(tl.at(None, 0.9667, 0.25, 0.0), (0, 0.5));
        let tl = Timeline { intro: None, last: 0, entry: 0.0, offset: 0.0, speed: 1.0, random_start: true };
        assert_eq!(tl.at(None, 1.0, 0.25, 0.5), (0, 0.75));
    }
}

/// export_animated.py attach.bin: the transforms carrying particle systems (paths from the prefab
/// root), each frame's world matrix (prefab-root space, Unity axes; 3 x 4 row-major), in
/// anim.bin's frame order.
pub struct Attach {
    pub paths: Vec<String>,
    mats: Vec<f32>,
}

/// A part texture read off-thread: its cache key, path, and pixels if this model was the first
/// to claim it (otherwise another model's upload is reused).
struct StagedTex {
    key: crate::render3d::TexKey,
    path: std::path::PathBuf,
    img: Option<Image>,
    claimed:bool,
}
impl Drop for StagedTex{fn drop(&mut self){if self.claimed{crate::render3d::release_decode_claim(&self.key);}}}

/// Baked vertex animation, kept quantized like anim_q.bin (10 bytes per vertex per frame
/// instead of 24 as f32): positions as u16 in the model's animated bounding box, normals as
/// i8 / 127. Frame-major: [frame][vertex].
struct Frames {
    q: Vec<QVert>,
    frame_bases: Option<Vec<usize>>,
    lo: [f32; 3],
    /// (max - min) / 65535 per axis.
    step: [f32; 3],
}

// Hashing/decoding happens while staging, never while sampling animation frames.
// Weak entries let the last owning model release its animation normally.
static FRAME_CACHE:std::sync::Mutex<Option<std::collections::HashMap<blake3::Hash,std::sync::Weak<Frames>>>>=std::sync::Mutex::new(None);
#[cfg(test)]
fn shared_frames(bytes:&[u8],quant:Option<([f32;3],[f32;3])>)->std::sync::Arc<Frames>{
    shared_frames_for_model(bytes,quant,0)
}
fn shared_frames_for_model(bytes:&[u8],quant:Option<([f32;3],[f32;3])>,nverts:usize)->std::sync::Arc<Frames>{
    let mut hash=blake3::Hasher::new();hash.update(&[quant.is_some() as u8]);
    if let Some((lo,hi))=quant{for v in lo.into_iter().chain(hi){hash.update(&v.to_bits().to_le_bytes());}}
    hash.update(&(nverts as u64).to_le_bytes());hash.update(bytes);let key=hash.finalize();
    {
        let cache=FRAME_CACHE.lock().unwrap_or_else(|e|e.into_inner());
        if let Some(frames)=cache.as_ref().and_then(|c|c.get(&key)).and_then(std::sync::Weak::upgrade){return frames;}
    }
    let mut decoded=match quant{Some((lo,hi))=>Frames::from_q(bytes,lo,hi),None=>Frames::from_f32(bytes)};
    decoded.deduplicate_frames(bytes,nverts,if quant.is_some(){10}else{24});
    let decoded=std::sync::Arc::new(decoded);
    let mut cache=FRAME_CACHE.lock().unwrap_or_else(|e|e.into_inner());let cache=cache.get_or_insert_with(Default::default);
    // Another staging worker may have finished the same data while we decoded.
    if let Some(frames)=cache.get(&key).and_then(std::sync::Weak::upgrade){return frames;}
    if cache.len()>4096{cache.retain(|_,v|v.strong_count()>0);}
    cache.insert(key,std::sync::Arc::downgrade(&decoded));decoded
}

#[derive(Clone, Copy)]
struct QVert {
    p: [u16; 3],
    n: [i8; 3],
}

impl Frames {
    fn frame_base(&self, frame:usize, nverts:usize)->usize {
        self.frame_bases.as_ref().map_or(frame*nverts,|bases|bases[frame])
    }

    /// Share byte-identical whole frames. Resolve offsets once per model pose,
    /// leaving the vertex interpolation loop and its memory layout unchanged.
    fn deduplicate_frames(&mut self,source:&[u8],nverts:usize,stride:usize) {
        let Some(frame_bytes)=nverts.checked_mul(stride).filter(|&n|n>0) else{return};
        if source.len()%frame_bytes!=0 || source.len()/frame_bytes<2{return;}
        let mut buckets:std::collections::HashMap<blake3::Hash,Vec<usize>>=Default::default();
        let mut unique=Vec::new();
        let mut bases=Vec::with_capacity(source.len()/frame_bytes);
        for (i,frame) in source.chunks_exact(frame_bytes).enumerate(){
            let key=blake3::hash(frame);
            let candidates=buckets.entry(key).or_default();
            if let Some(&original)=candidates.iter().find(|&&j|&source[j*frame_bytes..(j+1)*frame_bytes]==frame){
                bases.push(bases[original]);
            }else{
                bases.push(unique.len()*nverts);unique.push(i);candidates.push(i);
            }
        }
        let old_bytes=self.q.len()*std::mem::size_of::<QVert>();
        let new_bytes=unique.len()*nverts*std::mem::size_of::<QVert>()+bases.len()*std::mem::size_of::<usize>();
        if new_bytes>=old_bytes*9/10{return;}
        let mut compact=Vec::with_capacity(unique.len()*nverts);
        for frame in unique {compact.extend_from_slice(&self.q[frame*nverts..(frame+1)*nverts]);}
        self.q=compact;self.frame_bases=Some(bases);
    }
    fn from_q(ab: &[u8], lo: [f32; 3], hi: [f32; 3]) -> Self {
        let q = ab
            .chunks_exact(10)
            .map(|c| QVert { p: [0, 1, 2].map(|k| u16::from_le_bytes([c[2 * k], c[2 * k + 1]])), n: [0, 1, 2].map(|k| c[6 + k] as i8) })
            .collect();
        Self { q, frame_bases: None, lo, step: [0, 1, 2].map(|k| (hi[k] - lo[k]) / 65535.0) }
    }

    fn float_bounds(ab:&[u8])->([f32;3],[f32;3]) {
        if ab.len()<24{return ([0.0;3],[0.0;3]);}
        let (mut lo,mut hi)=([f32::MAX;3],[f32::MIN;3]);
        for c in ab.chunks_exact(24){for k in 0..3{
            let v=f32::from_le_bytes(c[k*4..k*4+4].try_into().unwrap());
            lo[k]=lo[k].min(v);hi[k]=hi[k].max(v);
        }}
        (lo,hi)
    }

    /// The f32 anim.bin ([px py pz nx ny nz] per vertex), quantized the same way as
    /// compact_anims.py (1/65535 of the animated bounds).
    fn from_f32(ab: &[u8]) -> Self {
        let (lo, hi) = Self::float_bounds(ab);
        let span = [0, 1, 2].map(|k| (hi[k] - lo[k]).max(1e-9));
        let q = ab
            .chunks_exact(24)
            .map(|bytes| {
                let c:[f32;6]=[0,1,2,3,4,5].map(|k|f32::from_le_bytes(bytes[k*4..k*4+4].try_into().unwrap()));
                QVert {
                p: [0, 1, 2].map(|k| (((c[k] - lo[k]) / span[k]) * 65535.0).round().clamp(0.0, 65535.0) as u16),
                n: [3, 4, 5].map(|k| (c[k].clamp(-1.0, 1.0) * 127.0).round() as i8),
            }})
            .collect();
        Self { q, frame_bases: None, lo, step: [0, 1, 2].map(|k| (hi[k] - lo[k]) / 65535.0) }
    }

    /// Position and normal blended between two frame vertices.
    #[inline]
    fn lerp(&self, i0: usize, i1: usize, u: f32) -> ([f32; 3], [f32; 3]) {
        let (a, b) = (self.q[i0], self.q[i1]);
        let p = [0, 1, 2].map(|k| self.lo[k] + (a.p[k] as f32 * (1.0 - u) + b.p[k] as f32 * u) * self.step[k]);
        let n = [0, 1, 2].map(|k| (a.n[k] as f32 * (1.0 - u) + b.n[k] as f32 * u) * (1.0 / 127.0));
        (p, n)
    }
}

/// Offline migration uses the exact existing runtime quantizer, including its
/// f32 arithmetic and rounding. This does not add another quality reduction.
pub(crate) fn write_runtime_quantized(source:&[u8],writer:&mut impl std::io::Write)
    ->std::io::Result<([f32;3],[f32;3],blake3::Hash)> {
    let (lo,hi)=Frames::float_bounds(source);
    let frames=Frames::from_f32(source);
    let mut hash=blake3::Hasher::new();
    let mut bytes=Vec::with_capacity(1024*1024+10);
    for v in frames.q {
        for p in v.p {bytes.extend_from_slice(&p.to_le_bytes());}
        bytes.extend(v.n.map(|x|x as u8));bytes.push(0);
        if bytes.len()>=1024*1024 {hash.update(&bytes);writer.write_all(&bytes)?;bytes.clear();}
    }
    hash.update(&bytes);writer.write_all(&bytes)?;
    Ok((lo,hi,hash.finalize()))
}

fn decode(path: &Path) -> Option<Image> {
    Image::from_file_with_format(&std::fs::read(path).ok()?, None).ok()
}

impl AnimModel {
    pub async fn load(dir: &Path) -> Option<Self> {
        let path = dir.to_owned();
        let staged = crate::load_work::spawn(move || Self::stage(&path)).await?;
        Some(Self::from_staged_cooperative(staged).await)
    }

    /// Uploads a staged model's textures (mipmapped, as `load` always did).
    pub fn from_staged(st: Staged) -> Self {
        let parts = st
            .parts
            .into_iter()
            .map(|p| Part {
                tex: p.tex.and_then(|t| crate::render3d::cache_tex(&t.key, t.img.as_ref(), &t.path)),
                voff: p.voff,
                vcount: p.vcount,
                uv: p.uv,
                chunks: p.chunks,
                outline: p.outline,
                outline_color: p.outline_color,
                vout: p.vout,
                blink_only: p.blink_only,
                cull: p.cull,
                fx_spec: p.fx_spec,
                spin: p.spin,
            })
            .collect::<Vec<_>>();
        let fx = parts.iter().map(|p| p.fx_spec.as_ref().and_then(|s| make_fx(s))).collect();
        let shadow = st.shadow.map(|s| Shadow { tex: upload_shadow(&s.tex), size: s.size, pos: s.pos });
        Self { shadow, parts, fx, clips: st.clips, nverts: st.nverts, frames: st.frames, attach: st.attach, states: st.states, state_flags: st.state_flags, timeline: st.timeline, legacy_scratch:(!pose_reuse_enabled()).then(Default::default),tilt: None, mirror_x: false, blend: None }
    }

    async fn from_staged_cooperative(st:Staged)->Self{
        let mut budget=crate::load_work::Budget::new();let mut parts=Vec::with_capacity(st.parts.len());
        for p in st.parts{
            let tex=if let Some(mut t)=p.tex{
                if let Some(texture)=crate::render3d::cached_tex(&t.key){Some(texture)}
                else if let Some(texture)=crate::render3d::cache_tex_bct(&t.key,&t.path){Some(texture)}else{
                    let img=match t.img.take(){Some(img)=>Some(img),None=>{let path=t.path.clone();crate::load_work::spawn(move||decode(&path)).await}};
                    if let Some(img)=img{Some(crate::render3d::cache_tex_cooperative(&t.key,&img).await)}else{None}
                }
            }else{None};
            parts.push(Part{
                tex,
                voff:p.voff,vcount:p.vcount,uv:p.uv,chunks:p.chunks,outline:p.outline,
                outline_color:p.outline_color,vout:p.vout,blink_only:p.blink_only,cull:p.cull,fx_spec:p.fx_spec,spin:p.spin,
            });budget.checkpoint().await;
        }
        let fx=parts.iter().map(|p|p.fx_spec.as_ref().and_then(|s|make_fx(s))).collect();
        let shadow=if let Some(s)=st.shadow{let tex=upload_shadow_cooperative(&s.tex).await;Some(Shadow{tex,size:s.size,pos:s.pos})}else{None};
        Self{shadow,parts,fx,clips:st.clips,nverts:st.nverts,frames:st.frames,attach:st.attach,states:st.states,state_flags:st.state_flags,timeline:st.timeline,legacy_scratch:(!pose_reuse_enabled()).then(Default::default),tilt:None,mirror_x:false,blend:None}
    }

    /// Reads and decodes a model directory without touching the GPU (safe off the main thread).
    pub fn stage(dir: &Path) -> Option<Staged> {
        let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("meta.json")).ok()?).ok()?;
        let anims = meta["anims"].as_array()?;
        let vb = crate::packed::read(&dir.join("verts.bin")).ok()?;
        let ib = crate::packed::read(&dir.join("idx.bin")).ok()?;
        // anim_q.bin (tools/assets/compact_anims.py): per vertex per frame 3 x u16 position in the
        // meta "quant" box, 3 x i8 normal, 1 pad; else the original f32 anim.bin.
        let quant = meta.get("quant").and_then(|q| {
            let v = |k: &str| -> Option<[f32; 3]> {
                let a = q[k].as_array()?;
                Some([0, 1, 2].map(|i| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32))
            };
            Some((v("min")?, v("max")?))
        });
        let stride = if quant.is_some() { 10 } else { 24 };
        let frame_count = anims.iter().try_fold(0u64, |end, a| {
            Some(end.max(a["offset"].as_u64()?.checked_add(a["frames"].as_u64()?)?))
        })?;
        let expected = frame_count.checked_mul(meta["vertex_count"].as_u64()?)?.checked_mul(stride)?;
        let ab = crate::animation_storage::read(dir, if quant.is_some() { "anim_q.bin" } else { "anim.bin" }, expected).ok()?;
        let ob = crate::packed::read(&dir.join("outline.bin")).unwrap_or_default();
        let f = |b: &[u8], o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let nverts = meta["vertex_count"].as_u64()? as usize;
        let mut parts = Vec::new();
        // Spinning parts by their meta.json index (spin.json).
        let spins: std::collections::HashMap<usize, (f32, f32)> = std::fs::read_to_string(dir.join("spin.json")).ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v["parts"].as_array().map(|a| a.iter().filter_map(|e| Some((e["index"].as_u64()? as usize, (e["rps"].as_f64()? as f32, e["start"].as_f64()? as f32)))).collect()))
            .unwrap_or_default();
        for (part_index, p) in meta["parts"].as_array()?.iter().enumerate() {
            let (voff, vcount) = (p["voff"].as_u64()? as usize, p["vcount"].as_u64()? as usize);
            let (ioff, icount) = (p["ioff"].as_u64()? as usize, p["icount"].as_u64()? as usize);
            // A part past the end of its data or the model's vertices (a truncated or stale
            // export): the model doesn't load (indexing past the end panicked, here or per frame).
            let end = |off: usize, count: usize, size: usize| off.checked_add(count).and_then(|n| n.checked_mul(size));
            if end(voff, vcount, 20).is_none_or(|e| e > vb.len()) || end(ioff, icount, 4).is_none_or(|e| e > ib.len()) || voff + vcount > nverts {
                eprintln!("model {}: part {part_index} lies past the end of its data", dir.display());
                return None;
            }
            let uv = (0..vcount).map(|k| vec2(f(&vb, (voff + k) * 20 + 12), 1.0 - f(&vb, (voff + k) * 20 + 16))).collect();
            let idx: Vec<u16> = (0..icount)
                .map(|k| u32::from_le_bytes(ib[(ioff + k) * 4..(ioff + k) * 4 + 4].try_into().unwrap()) as u16)
                .collect();
            if idx.iter().any(|&i| i as usize >= vcount) {
                eprintln!("model {}: part {part_index} has indices past its vertices", dir.display());
                return None;
            }
            let tex = p["texture"].as_str().and_then(|t| {
                let path = dir.join(t);
                let key = crate::render3d::tex_key(&path, true)?;
                let claimed=crate::render3d::claim_tex(&key);
                // (A texture with the game's compressed data (.bct) isn't decoded: it uploads that.)
                let img = if claimed && crate::render3d::bct_path(&path).is_none() { decode(&path) } else { None };
                Some(StagedTex { key, path, img, claimed })
            });
            // STAND-IN: untextured quads are effect planes (glows) whose particle / additive
            // materials aren't exported; drawn plain they'd be white squares, so they're left out.
            let fx_spec = p["shader_file"].is_string().then(|| std::sync::Arc::new((dir.to_path_buf(), p.clone())));
            if tex.is_none() && vcount <= 4 && fx_spec.is_none() {
                continue;
            }
            let oc = p["outline_color"].as_array();
            let outline_color = match oc {
                Some(c) => [0, 1, 2, 3].map(|i| (c.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8),
                None => [30, 20, 15, 255],
            };
            let name = p["name"].as_str().unwrap_or("");
            let outline = p["outline"].as_f64().unwrap_or(0.0) as f32;
            // Baked "Flat_" parts (no material _Outline): NinjaKiwi/SimpleUnlitOutline's
            // BAKED_MESHES outline pass (DXBC) pushes out by vertex alpha x _OutlineColor.a and
            // colours with the vertex rgb. export_animated.py stored alpha x 0.97 (an earlier
            // guess at the width), so that factor is swapped for the material's alpha here.
            let baked_k = if outline == 0.0 {
                oc.and_then(|c| c.get(3)).and_then(|a| a.as_f64()).unwrap_or(1.0) as f32 / 0.97
            } else {
                1.0
            };
            let vout: Vec<([u8; 4], f32)> = if ob.len() >= (voff + vcount) * 16 {
                (0..vcount)
                    .map(|k| {
                        let o = (voff + k) * 16;
                        let c = |i: usize| (f(&ob, o + i * 4).clamp(0.0, 1.0) * 255.0) as u8;
                        ([c(0), c(1), c(2), 255], f(&ob, o + 12) * baked_k)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let chunks = split_chunks(&idx, vcount).into_iter().map(|(v,i)|(v,i.into())).collect();
            parts.push(Part {
                // Eyelid meshes ("MonkeyEyelidsGeo", "Blink", "EngineerBlink", "NinjaEyeBlinkGeo",
                // "MermonkeyEyelid"...): shown only while blinking.
                // Wizard and Super Monkey name theirs "LOD_1": the blink material gives them away.
                // (Only there: the Buccaneer's body, "MonkeyBodyGEO" / "MonkeyGeo", wears
                // "BuccaneerMonkeyBlink" and is always shown: the home Halloween pop-up, Hot Shot.)
                blink_only: {
                    let n = name.to_lowercase();
                    let m = p["material"].as_str().unwrap_or("").to_lowercase();
                    n.contains("eyelid") || n.contains("blink") || (n == "lod_1" && m.contains("blink"))
                },
                voff,
                vcount,
                uv,
                chunks,
                tex,
                outline: vout.iter().map(|v| v.1).fold(outline, f32::max),
                outline_color,
                vout,
                cull: cull_face(&p["cull"]),
                fx_spec,
                spin: spins.get(&part_index).copied(),
            });
        }
        let clips: Vec<Clip> = anims
            .iter()
            .map(|a| Clip {
                name: a["name"].as_str().unwrap_or("").to_string(),
                // (At least one: frame indices are taken modulo it.)
                frames: (a["frames"].as_u64().unwrap_or(1) as usize).max(1),
                fps: a["fps"].as_f64().unwrap_or(60.0) as f32,
                looping: a["loop"].as_bool().unwrap_or(false),
                offset: a["offset"].as_u64().unwrap_or(0) as usize,
                duration: a["duration"].as_f64().unwrap_or(1.0) as f32,
                place: a["role"] == "place",
                role: a["role"].as_str().unwrap_or("").to_string(),
                weight: a["weight"].as_f64().unwrap_or(0.0) as f32,
            })
            .collect();
        // (No clip: nothing to pose it with; drawing indexed clip 0.)
        if clips.is_empty() {
            return None;
        }
        let frames = shared_frames_for_model(&ab,quant,nverts);
        let shadow = match meta["shadow"].as_object() {
            Some(s) => decode(&dir.join("shadow.png")).map(|tex| {
                let pos = s["pos"].as_array().map_or([0.0, 0.0], |p| [0, 1].map(|i| p.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32));
                Shadow { tex, size: s["size"].as_f64().unwrap_or(0.0) as f32, pos }
            }),
            None => None,
        };
        let attach = meta["attach"].as_array().filter(|a| !a.is_empty()).and_then(|a| {
            let paths: Vec<String> = a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            let total: usize = anims.iter().filter_map(|a| Some(a["offset"].as_u64()? as usize + a["frames"].as_u64()? as usize)).max()?;
            // Boss models keep it compressed (export_bosses.py): it's most of their size.
            let b = match std::fs::read(dir.join("attach.bin.zst")) {
                Ok(packed) => zstd::stream::decode_all(&packed[..]).ok()?,
                Err(_) => std::fs::read(dir.join("attach.bin")).ok()?,
            };
            (b.len() == total * paths.len() * 48).then(|| {
                let mats = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
                std::sync::Arc::new(Attach { paths, mats })
            })
        });
        let states: Vec<Option<String>> = std::fs::read_to_string(dir.join("states.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let state_flags: Vec<[i32; 3]> = std::fs::read_to_string(dir.join("state_flags.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let timeline = meta.get("timeline").filter(|t| t.is_object()).and_then(|t| {
            let clip = |k: &str| t[k].as_str().and_then(|n| clips.iter().position(|c: &Clip| c.name == n));
            let f = |k: &str, d: f64| t[k].as_f64().unwrap_or(d) as f32;
            Some(Timeline {
                intro: clip("intro"),
                last: clip("final")?,
                entry: f("entry", 0.0),
                offset: f("offset", 0.0),
                speed: f("speed", 1.0),
                random_start: t["random_start"].as_bool().unwrap_or(false),
            })
        });
        Some(Staged { shadow, parts, clips, nverts, frames, attach, states, state_flags, timeline })
    }

    pub fn vertex_count(&self) -> usize {
        self.nverts
    }

    /// Whether the export has attach.bin (joints carrying particle systems).
    pub fn has_attach(&self) -> bool {
        self.attach.is_some()
    }

    /// The frames clip `c` at `t` seconds blends, as `meshes` picks them.
    fn frame_pair(&self, c: usize, t: f32) -> (usize, usize, f32) {
        let clip = &self.clips[c];
        let ft = t * clip.fps;
        if clip.looping {
            let n = clip.frames as f32;
            let x = ft.rem_euclid(n);
            let a = x.floor() as usize % clip.frames;
            (clip.offset + a, clip.offset + (a + 1) % clip.frames, x.fract())
        } else {
            let x = ft.clamp(0.0, (clip.frames - 1) as f32);
            let a = x.floor() as usize;
            (clip.offset + a, clip.offset + (a + 1).min(clip.frames - 1), x.fract())
        }
    }

    /// The particle-system transforms' world matrices (prefab-root space, Unity axes) at clip `c`,
    /// `t` seconds, blended between frames as the vertices are and with the model's tilt.
    pub fn attach_mats(&self, c: usize, t: f32) -> Vec<(&str, Mat4)> {
        let Some(at) = &self.attach else { return Vec::new() };
        if c >= self.clips.len() {
            return Vec::new();
        }
        let (f0, f1, u) = self.frame_pair(c, t);
        let n = at.paths.len();
        let tilt = self.tilt.map_or(Mat4::IDENTITY, |(p, r, k)| {
            // `tilted`: scale, roll about z (x, y), then pitch (y, z).
            let roll = Mat4::from_cols(vec4(r.cos(), r.sin(), 0.0, 0.0), vec4(-r.sin(), r.cos(), 0.0, 0.0), Vec4::Z, Vec4::W);
            let pitch = Mat4::from_cols(Vec4::X, vec4(0.0, p.cos(), -p.sin(), 0.0), vec4(0.0, p.sin(), p.cos(), 0.0), Vec4::W);
            pitch * roll * Mat4::from_scale(Vec3::splat(k))
        });
        at.paths
            .iter()
            .enumerate()
            .map(|(j, path)| {
                let m = |f: usize| -> [f32; 12] {
                    let o = (f * n + j) * 12;
                    std::array::from_fn(|i| at.mats.get(o + i).copied().unwrap_or(0.0))
                };
                let (a, b) = (m(f0), m(f1));
                let r: [f32; 12] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u);
                let mat = Mat4::from_cols(
                    vec4(r[0], r[4], r[8], 0.0),
                    vec4(r[1], r[5], r[9], 0.0),
                    vec4(r[2], r[6], r[10], 0.0),
                    vec4(r[3], r[7], r[11], 1.0),
                );
                (path.as_str(), tilt * mat)
            })
            .collect()
    }

    /// Draws the ground shadow flat under the tower at Unity `pos`.
    pub fn draw_shadow(&self, pos: [f32; 3], yaw: f32) {
        let Some(s) = &self.shadow else { return };
        let (sn, co) = yaw.sin_cos();
        let k = display_scale();
        let (x, z) = ((s.pos[0] * co + s.pos[1] * sn) * k, (-s.pos[0] * sn + s.pos[1] * co) * k);
        crate::render3d::flat_sprite(&s.tex, pos[0] + x, pos[1] + 0.3, pos[2] + z, s.size * k, s.size * k, [0.5, 0.5], [1.0, 0.0]);
    }

    /// The throw clip: "Attack", "CrossbowAttack", "JuggernautAttack", ...
    pub fn attack_clip(&self) -> Option<usize> {
        self.attack_clip_n(0)
    }

    /// The attack clips: those named "...Attack"; else any clip with "Attack" in its name that
    /// isn't an idle (Dartling's "RocketAttack1-4", "MAD@AttackR / L", Engineer's
    /// "XXXLTrap@AttackL / R", Mortar's "Artillery@Attack1-3", Druid's "DruidAttackaLightning"),
    /// sorted by name.
    pub fn attack_clips(&self) -> Vec<usize> {
        let exact: Vec<usize> = (0..self.clips.len()).filter(|&c| self.clips[c].name.ends_with("Attack")).collect();
        if !exact.is_empty() {
            return exact;
        }
        let mut v: Vec<usize> = (0..self.clips.len())
            .filter(|&c| {
                let n = self.clips[c].name.to_ascii_lowercase();
                n.contains("attack") && !n.contains("idle") && self.clips[c].role != "attack_idle"
            })
            .collect();
        v.sort_by(|a, b| self.clips[*a].name.cmp(&self.clips[*b].name));
        v.dedup_by(|a, b| self.clips[*a].name == self.clips[*b].name);
        // Only one family alternates: the first name's stem without a trailing number or side
        // (Attack1-3, AttackL / R, AttackLeft / Middle / Right), not unrelated attacks (Beast
        // Handler's AttackContribute vs AttackStick).
        fn stem(n: &str) -> &str {
            let n = n.trim_end_matches(|c: char| c.is_ascii_digit());
            for suf in ["Left", "Right", "Middle", "Mid", "Both", "LH", "RH", "L", "R"] {
                if let Some(x) = n.strip_suffix(suf) {
                    return x.trim_end_matches(|c: char| c.is_ascii_digit());
                }
            }
            n
        }
        if let Some(&first) = v.first() {
            let s0 = stem(&self.clips[first].name).to_string();
            v.retain(|&c| stem(&self.clips[c].name) == s0);
        }
        v
    }

    /// The attack clip for the tower's `n`th throw: several alternate in turn (AlternateAnimationModel
    /// cycles the animator's attack states). STAND-IN: the animator's state-to-clip order isn't
    /// exported; the clips are taken in name order.
    /// The clip of animation state `n` (Weapon.SetAnimation), when the model's states name one it has.
    /// MonkeyAnimationController.SetState (VERIFIED-DECOMP @0x1815264c0) plays state `n` only when
    /// it is within animationStatesByIndex: false when the model's list is known and `n` is past it.
    pub fn state_in_range(&self, n: i32) -> bool {
        self.states.is_empty() || (n as usize) < self.states.len()
    }

    /// Whether state `n` arriving while state `cur` plays restarts at once (PlayableAnimator.Play
    /// @0x1815296e0): the playing state's interruptibleBehaviour 0 lets an equal or higher priority
    /// in, 1 only a higher one, 2 any; otherwise the new state is queued for the clip's end.
    /// Without exported flags: queued (the old behaviour).
    pub fn state_interrupts(&self, cur: i32, n: i32) -> bool {
        let (Some(c), Some(f)) = (self.state_flags.get(cur.max(0) as usize), self.state_flags.get(n.max(0) as usize)) else { return false };
        match c[1] {
            0 => f[0] >= c[0],
            1 => f[0] > c[0],
            2 => true,
            _ => false,
        }
    }

    pub fn state_clip(&self, n: i32) -> Option<usize> {
        let name = self.states.get(usize::try_from(n).ok()?)?.as_deref()?;
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn attack_clip_n(&self, n: u32) -> Option<usize> {
        let v = self.attack_clips();
        (!v.is_empty()).then(|| v[n as usize % v.len()])
    }

    /// A Beast Handler pet's strike: "AttackRake", "Launch", "Snatch" (their animators have no
    /// plain "Attack" state).
    pub fn pet_attack_clip(&self) -> Option<usize> {
        // (The Beast Handler birds: "Snatch", "HornedOwl_Snatch", "Puoakai_Snatch"...)
        self.clips.iter().position(|c| (c.name.starts_with("Attack") && !c.name.contains("Idle")) || c.name == "Launch" || c.name.ends_with("Snatch"))
    }

    /// The idle loop: "DartIdle", "CrossbowIdle", "Spike-o-pultIdle", ... ("AttackIdle" only as a fallback).
    /// A part drawn with the game's translated shader (queued for `draw_fx` when posed).
    pub fn has_fx(&self) -> bool {
        self.fx.iter().any(Option::is_some)
    }

    pub fn idle_clip(&self) -> usize {
        // State 0 is the idle: MonkeyAnimationController.SetState (@0x1815264c0) clamps to 0 and
        // SelectIdleHighQuality (@0x181526070) picks between it and the IdleVariants. Name order
        // picked another controller's clip on 116 models (Druid 3xx's body idled as Ball
        // Lightning's BallLightningIdle, Desperado 030+ as "Idle" instead of IdleRifle).
        if let Some(c) = self.state_clip(0) {
            return c;
        }
        self.clips
            .iter()
            .position(|c| c.name.ends_with("Idle") && !c.name.ends_with("AttackIdle"))
            .or_else(|| self.clips.iter().position(|c| c.name.ends_with("Idle")))
            // (A plain-Animator display without states.json: Mermonkey 3xx+'s TentacleIdle1.)
            .or_else(|| self.clips.iter().position(|c| c.name.contains("Idle")))
            // (The Beast Handler birds' entry state: "Hover", "HornedOwl_Hover"...)
            .or_else(|| self.clips.iter().position(|c| c.name.ends_with("Hover")))
            .unwrap_or(0)
    }

    /// The first clip whose name contains `part` ("Thrash": GW-Proj-Thrash, Orca-Proj-Thrash...).
    pub fn clip_containing(&self, part: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name.contains(part))
    }

    /// The clip called `name` (a one-off the game triggers: "TrueSunGodUpgrade"...).
    /// `PLACE_CLIP` is the model's placement clip, whatever it's called.
    pub fn clip_named(&self, name: &str) -> Option<usize> {
        if name == PLACE_CLIP {
            return self.clips.iter().position(|c| c.place);
        }
        if name == UPGRADE_CLIP {
            // Psi has one per path stage (Upgrade_P1..P3); which plays when isn't known yet.
            let ups: Vec<usize> = (0..self.clips.len()).filter(|&c| self.clips[c].role == "upgrade").collect();
            return (ups.len() == 1).then(|| ups[0]);
        }
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn clip_duration(&self, c: usize) -> f32 {
        self.clips[c].duration
    }

    /// A projectile display with an Animator timeline: the clip and its time `age` seconds after
    /// the display was made (`phase` in [0, 1): where a random-start clip begins).
    pub fn timeline_pose(&self, age: f32, phase: f32) -> Option<(usize, f32)> {
        let tl = self.timeline.as_ref()?;
        Some(tl.at(tl.intro.map(|i| self.clips[i].duration), self.clips[tl.last].duration, age, phase))
    }

    pub fn clip_name(&self, c: usize) -> &str {
        &self.clips[c].name
    }

    /// The idle to show and its time (MonkeyAnimationController.SelectIdleHighQuality /
    /// OnPlayableLoop): AttackIdle for ATTACK_IDLE_SUSTAIN after an attack (`since`: seconds
    /// since it); otherwise the idle loop, and each time a loop ends the next is picked by weight
    /// from it and the idle variants (looking around, scratching...). `pick` (clip, start) keeps
    /// the choice between frames; `since` is also the clock.
    pub fn idle_pose(&self, attacked: bool, since: f32, pick: &mut (usize, f32)) -> (usize, f32) {
        if attacked && since < ATTACK_IDLE_SUSTAIN {
            if let Some(a) = self.clips.iter().position(|c| c.role == "attack_idle") {
                *pick = (usize::MAX, 0.0);
                return (a, since);
            }
        }
        let idle = self.idle_clip();
        let valid = |c: usize| c == idle || self.clips.get(c).is_some_and(|x| x.role == "idle_variant");
        if !valid(pick.0) || since < pick.1 {
            *pick = (idle, since);
        }
        while since - pick.1 >= self.clips[pick.0].duration.max(1.0 / 60.0) {
            let start = pick.1 + self.clips[pick.0].duration.max(1.0 / 60.0);
            let variants: Vec<usize> = (0..self.clips.len()).filter(|&c| self.clips[c].role == "idle_variant").collect();
            let total = IDLE_WEIGHT + variants.iter().map(|&c| self.clips[c].weight).sum::<f32>();
            let mut r = macroquad::rand::gen_range(0.0, total);
            let mut next = idle;
            for &c in &variants {
                if r < self.clips[c].weight {
                    next = c;
                    break;
                }
                r -= self.clips[c].weight;
            }
            *pick = (next, start);
        }
        (pick.0, since - pick.1)
    }

    /// Draws clip `c` at time `t` (seconds), yawed (Unity convention) and placed at Unity `pos`.
    /// `outline_scale` converts the material `_Outline` value to world units (the outline
    /// vertex shader's constant 0.7). `outline_color` replaces every outline colour (the
    /// selected tower's white outline).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, sh: &Shaders, c: usize, t: f32, pos: [f32; 3], yaw: f32, outline_scale: f32, blink: bool, outline_color: Option<[u8; 4]>) {
        let (meshes, outlines) = self.meshes(c, t, pos, yaw, outline_scale, blink, outline_color);
        draw_meshes(sh, &[&outlines], &[&meshes]);
    }

    /// The posed body meshes and outline meshes `draw` would draw.
    #[allow(clippy::too_many_arguments)]
    pub fn meshes(&mut self, c: usize, t: f32, pos: [f32; 3], yaw: f32, outline_scale: f32, blink: bool, outline_color: Option<[u8; 4]>) -> (Vec<PosedMesh>, Vec<PosedMesh>) {
        self.meshes_inner(c,t,pos,yaw,outline_scale,blink,outline_color,pose_reuse_enabled())
    }

    #[allow(clippy::too_many_arguments)]
    fn meshes_inner(&mut self,c:usize,t:f32,pos:[f32;3],yaw:f32,outline_scale:f32,blink:bool,outline_color:Option<[u8;4]>,reuse:bool)->(Vec<PosedMesh>,Vec<PosedMesh>){
        let clip = &self.clips[c];
        let ft = t * clip.fps;
        let (f0, f1, u) = if clip.looping {
            let n = clip.frames as f32;
            let x = ft.rem_euclid(n);
            let a = x.floor() as usize % clip.frames;
            (a, (a + 1) % clip.frames, x.fract())
        } else {
            let x = ft.clamp(0.0, (clip.frames - 1) as f32);
            let a = x.floor() as usize;
            (a, (a + 1).min(clip.frames - 1), x.fract())
        };
        let base0 = self.frames.frame_base(clip.offset + f0,self.nverts);
        let base1 = self.frames.frame_base(clip.offset + f1,self.nverts);
        // A crossfade's other pose: its frame pair and weight.
        let blend = self.blend.take().filter(|b| b.0 < self.clips.len() && b.2 > 0.0).map(|(bc, bt, w)| {
            let (g0, g1, bu) = self.frame_pair(bc, bt);
            (self.frames.frame_base(g0, self.nverts), self.frames.frame_base(g1, self.nverts), bu, w.min(1.0))
        });
        let (s, co) = yaw.sin_cos();
        let rot = |x: f32, z: f32| (x * co + z * s, -x * s + z * co);
        let tilt = self.tilt.map(|(p, r, k)| (p.sin_cos(), r.sin_cos(), k));
        let tilted = |v: [f32; 3], k: f32| -> [f32; 3] {
            let Some(((sp, cp), (sr, cr), _)) = tilt else { return v };
            let [x, y, z] = [v[0] * k, v[1] * k, v[2] * k];
            let (x, y) = (x * cr - y * sr, y * cr + x * sr);
            let (y, z) = (y * cp + z * sp, z * cp - y * sp);
            [x, y, z]
        };
        let scale = tilt.map_or(1.0, |t| t.2);
        let mirror = self.mirror_x;
        let cull_of = |c: CullFace| match (mirror, c) {
            (true, CullFace::Front) => CullFace::Back,
            (true, CullFace::Back) => CullFace::Front,
            (_, c) => c,
        };
        let mut meshes = Vec::with_capacity(self.parts.len());
        let mut outlines = Vec::new();
        let body_color = TINT.with(|t| t.get());
        let ds = DISPLAY_SCALE.with(|t| t.get());
        let (ds, dy) = match SQUASH.with(|t| t.get()) {
            1.0 => (ds, ds),
            tall => (ds / tall.sqrt(), ds * tall),
        };
        for (pi, part) in self.parts.iter().enumerate().filter(|(_, p)|blink||!p.blink_only){
            let (mut vertices,mut outline_vertices)=if reuse{
                (take_pose_vertices(part.vcount),if part.outline>0.0{take_pose_vertices(part.vcount)}else{Vec::new()})
            }else{let (mut v,mut o)=self.legacy_scratch.take().unwrap_or_default();v.clear();o.clear();(v,o)};
            // RotateDisplayModel.Update: startingRotation + game seconds x rotationsPerSecond x 360
            // degrees about the vertical (Unity's yaw), here through the part's centre this frame
            // (the rotor's hub; the game turns its transform, which bobs with the rig). (The game
            // also takes off the grandparent's world yaw so the rotor's world angle doesn't follow
            // the heli's turns: a symmetric rotor looks the same either way.)
            let spin = part.spin.map(|(rps, start)| {
                let t = f32::from_bits(SPIN_CLOCK.load(std::sync::atomic::Ordering::Relaxed));
                let a = (start + t * rps * 360.0).rem_euclid(360.0).to_radians();
                let mut c = [0.0f32; 3];
                for k in 0..part.vcount {
                    let (vp, _) = self.frames.lerp(base0 + part.voff + k, base1 + part.voff + k, u);
                    for i in 0..3 {
                        c[i] += vp[i];
                    }
                }
                let n = part.vcount.max(1) as f32;
                (a.sin_cos(), [c[0] / n, c[1] / n, c[2] / n])
            });
            for k in 0..part.vcount {
                let (mut vp, mut vn) = self.frames.lerp(base0 + part.voff + k, base1 + part.voff + k, u);
                if let Some((b0, b1, bu, w)) = blend {
                    let (bp, bn) = self.frames.lerp(b0 + part.voff + k, b1 + part.voff + k, bu);
                    for i in 0..3 {
                        vp[i] += (bp[i] - vp[i]) * w;
                        vn[i] += (bn[i] - vn[i]) * w;
                    }
                }
                if let Some(((s, c), o)) = spin {
                    let (x, z) = (vp[0] - o[0], vp[2] - o[2]);
                    vp[0] = o[0] + x * c + z * s;
                    vp[2] = o[2] - x * s + z * c;
                    let (x, z) = (vn[0], vn[2]);
                    vn[0] = x * c + z * s;
                    vn[2] = -x * s + z * c;
                }
                if mirror {
                    vp[0] = -vp[0];
                    vn[0] = -vn[0];
                }
                let (vp, vn) = (tilted(vp, scale), tilted(vn, 1.0));
                let (px, pz) = rot(vp[0], vp[2]);
                let (nx, nz) = rot(vn[0], vn[2]);
                let p = gl(px * ds + pos[0], vp[1] * dy + pos[1], pz * ds + pos[2]);
                let n = gl(nx, vn[1], nz).normalize_or_zero();
                vertices.push(Vertex { position: p, uv: part.uv[k], color: body_color, normal: n.extend(0.0) });
                if part.outline > 0.0 {
                    let (col, w) = part.vout.get(k).copied().unwrap_or((part.outline_color, part.outline));
                    outline_vertices.push(Vertex {
                        position: p,
                        uv: Vec2::ZERO,
                        color: outline_color.unwrap_or(col),
                        normal: n.extend(w * outline_scale),
                    });
                }
            }
            if let Some(fx) = self.fx.get(pi).cloned().flatten() {
                // Unlit and outlineless: posed with the body, drawn by draw_fx.
                let verts: Vec<Vertex> = vertices.drain(..).collect();
                for (vs, idx) in &part.chunks {
                    let v = if vs.is_empty() { verts.clone() } else { vs.iter().map(|&i| verts[i as usize]).collect() };
                    FX_QUEUE.with(|q| q.borrow_mut().push((fx.clone(), v, idx.to_vec())));
                }
                if reuse{recycle_pose_vertices(vertices);recycle_pose_vertices(outline_vertices);}else{self.legacy_scratch=Some((vertices,outline_vertices));}
                continue;
            }
            for (vs, idx) in &part.chunks {
                let pick = |src:&mut Vec<Vertex>| if !reuse{if vs.is_empty(){src.clone()}else{vs.iter().map(|&v|src[v as usize]).collect()}}else if vs.is_empty(){std::mem::take(src)}else{let mut out=take_pose_vertices(vs.len());out.extend(vs.iter().map(|&v|src[v as usize]));out};
                let has_outline=!outline_vertices.is_empty();
                meshes.push(PosedMesh { vertices: pick(&mut vertices), indices: idx.clone(), texture: part.tex.clone(), cull: cull_of(part.cull) });
                if has_outline {
                    outlines.push(PosedMesh { vertices: pick(&mut outline_vertices), indices: idx.clone(), texture: None, cull: cull_of(part.cull) });
                }
            }
            if reuse{recycle_pose_vertices(vertices);recycle_pose_vertices(outline_vertices);}else{self.legacy_scratch=Some((vertices,outline_vertices));}
        }
        (meshes, outlines)
    }
}

thread_local! {
    /// The colour the bodies posed now are multiplied by (a mod's tint; white otherwise).
    static TINT: std::cell::Cell<[u8; 4]> = const { std::cell::Cell::new([255; 4]) };
}
thread_local! {
    /// The uniform scale the models posed now get about their position (the Extras' size modes:
    /// Tower.SetGlobalScale / Bloon.globalBloonScale, display only; 1 otherwise).
    static DISPLAY_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}
pub fn set_display_scale(s: f32) {
    DISPLAY_SCALE.with(|t| t.set(s));
}
pub fn display_scale() -> f32 {
    DISPLAY_SCALE.with(|t| t.get())
}
thread_local! {
    /// How tall the models posed now stand (a mod's hop; 1: as they are), as wide the other way.
    static SQUASH: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}
pub fn set_squash(s: f32) {
    SQUASH.with(|t| t.set(s));
}
pub fn set_tint(rgb: Option<[u8; 3]>) {
    TINT.with(|t| t.set(rgb.map_or([255; 4], |c| [c[0], c[1], c[2], 255])));
}

thread_local! {
    /// Translated-shader parts posed this frame (material, vertices, indices), for draw_fx.
    static FX_QUEUE: std::cell::RefCell<Vec<(std::rc::Rc<crate::fx::Fx>, Vec<Vertex>, Vec<u16>)>> = Default::default();
}

/// The part's Fx: its shader from <local_extracted>/shaders (fx.rs looks two dirs above the
/// models dir it's given), textures from the model dir.
fn make_fx(spec: &(std::path::PathBuf, serde_json::Value)) -> Option<std::rc::Rc<crate::fx::Fx>> {
    let (dir, part) = spec;
    let root = dir.ancestors().find(|a| a.join("shaders").is_dir())?;
    crate::fx::Fx::new(&root.join("models").join("_"), part, |f| {
        let path = dir.join(f);
        let key = crate::render3d::tex_key(&path, false)?;
        crate::render3d::cache_tex(&key, None, &path)
    })
    .map(std::rc::Rc::new)
}

/// Draws (then clears) the translated-shader parts posed since the last call, in the current
/// 3D camera: after the towers, since they're effects (additive lightning...).
pub fn draw_fx(time: f32) {
    let vp = unsafe { get_internal_gl() }.quad_gl.get_projection_matrix() * Mat4::from_scale(vec3(1.0, 1.0, -1.0));
    let items = FX_QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()));
    for (fx, vertices, indices) in items {
        fx.draw(&Mesh { vertices, indices, texture: None }, vp, time);
    }
}

/// Splits a part's triangles into draws within macroquad's batch size (see `Part::chunks`).
fn split_chunks(idx: &[u16], vcount: usize) -> Vec<(Vec<u16>, Vec<u16>)> {
    crate::render3d::split_indexed_mesh(idx,vcount)
}

/// Every outline first, then every body, so no outline is drawn over any part of a tower (also
/// across models that make up one tower, like a Paragon's legs and top).
pub fn draw_meshes(sh: &Shaders, outlines: &[&[PosedMesh]], meshes: &[&[PosedMesh]]) {
    // A pass per cull (a material switch flushes the batch), each in the order given.
    const CULLS: [CullFace; 3] = [CullFace::Nothing, CullFace::Front, CullFace::Back];
    for cull in CULLS {
        let mat = sh.for_cull(cull).1;
        let mut using = false;
        for m in outlines.iter().flat_map(|x| x.iter()).filter(|m| m.cull == cull) {
            if !using {
                gl_use_material(mat);
                mat.set_uniform("Forward", sh.forward);
                using = true;
            }
            crate::render3d::draw_geometry(&m.vertices,&m.indices,m.texture.as_ref());
        }
    }
    for (c, cull) in CULLS.into_iter().enumerate() {
        let mut using = false;
        for m in meshes.iter().flat_map(|x| x.iter()).filter(|m| m.cull == cull) {
            if !using {
                // (A mod's `models` override in a match's world pass: mod_shaders.)
                let ov = crate::mod_shaders::model_override(c);
                gl_use_material(ov.as_ref().unwrap_or(sh.for_cull(cull).0));
                using = true;
            }
            crate::render3d::draw_geometry(&m.vertices,&m.indices,m.texture.as_ref());
        }
    }
    gl_use_default_material();
}

/// Opt-in A/B check against the original macroquad mesh submission. No readback
/// or profiling occurs during ordinary play.
pub async fn verify_draw_submission(root:&Path){
    fn reference(sh:&Shaders,outlines:&[PosedMesh],meshes:&[PosedMesh]){
        gl_use_material(&sh.outline);sh.outline.set_uniform("Forward",sh.forward);
        for m in outlines{draw_mesh(&Mesh{vertices:m.vertices.clone(),indices:m.indices.to_vec(),texture:m.texture.clone()});}
        gl_use_material(&sh.unlit);
        for m in meshes{draw_mesh(&Mesh{vertices:m.vertices.clone(),indices:m.indices.to_vec(),texture:m.texture.clone()});}
        gl_use_default_material();
    }
    let shaders=Shaders::new();let rt=render_target_ex(256,256,RenderTargetParams{sample_count:1,depth:true});
    let mut camera=crate::render3d::camera([0.0,0.0],256.0,256.0);camera.fovy=70.0;camera.render_target=Some(rt.clone());
    let dir=root.join("models/DartMonkey/tiers");let index:serde_json::Value=serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
    let mut cases=0;
    for tier in ["000","500"]{
        let mut model=AnimModel::load(&dir.join(index[tier].as_str().unwrap())).await.expect("Dart tier model");
        for variant in 0..4{
            model.tilt=if variant==3{Some((0.2,-0.1,1.2))}else{None};
            let clip=if variant%2==0{model.idle_clip()}else{model.attack_clip().unwrap_or_else(||model.idle_clip())};
            let (body,outlines)=model.meshes(clip,0.137,[0.0,0.0,0.0],variant as f32*0.7,0.7,variant%2==0,if variant==2{Some([255;4])}else{None});
            let (old_body,old_outlines)=model.meshes_inner(clip,0.137,[0.0,0.0,0.0],variant as f32*0.7,0.7,variant%2==0,if variant==2{Some([255;4])}else{None},false);
            for (old,new) in old_body.iter().chain(&old_outlines).zip(body.iter().chain(&outlines)){
                assert_eq!(old.vertices.len(),new.vertices.len());
                for (a,b) in old.vertices.iter().zip(&new.vertices){
                    assert_eq!(a.position.to_array().map(f32::to_bits),b.position.to_array().map(f32::to_bits));
                    assert_eq!(a.normal.to_array().map(f32::to_bits),b.normal.to_array().map(f32::to_bits));
                    assert_eq!(a.uv.to_array().map(f32::to_bits),b.uv.to_array().map(f32::to_bits));assert_eq!(a.color,b.color);
                }
            }
            for outline in &outlines{assert!(body.iter().any(|m|std::sync::Arc::ptr_eq(&m.indices,&outline.indices)),"body and outline must share index storage");}
            set_camera(&camera);clear_background(BLACK);reference(&shaders,&old_outlines,&old_body);set_default_camera();
            let expected=rt.texture.get_texture_data();
            set_camera(&camera);clear_background(BLACK);draw_meshes(&shaders,&[&outlines],&[&body]);set_default_camera();
            assert_eq!(expected.bytes,rt.texture.get_texture_data().bytes,"GPU pixels changed at tier {tier}, case {variant}");
            assert!(expected.bytes.chunks_exact(4).any(|p|p[0]!=0||p[1]!=0||p[2]!=0),"comparison must draw visible geometry");cases+=1;
        }
        let (mut body,_)=model.meshes(model.idle_clip(),0.1,[0.0;3],0.0,0.7,false,None);
        let mut times=[0.0f64;2];
        for sample in 0..24{
            set_camera(&camera);clear_background(BLACK);gl_use_material(&shaders.unlit);
            let legacy=sample%2==0;let began=std::time::Instant::now();
            for _ in 0..80{for m in &mut body{
                if legacy{
                    // Move/recover the vertex buffer to isolate the old per-draw
                    // index allocation/copy, without adding a vertex clone.
                    let old=Mesh{vertices:std::mem::take(&mut m.vertices),indices:m.indices.to_vec(),texture:m.texture.clone()};
                    draw_mesh(&old);m.vertices=old.vertices;
                }else{crate::render3d::draw_geometry(&m.vertices,&m.indices,m.texture.as_ref());}
            }}
            if sample>=4{times[(!legacy) as usize]+=began.elapsed().as_secs_f64();}gl_use_default_material();set_default_camera();next_frame().await;
        }
        eprintln!("render submission tier {tier}: legacy {:.3} ms, shared {:.3} ms per 80 model submissions",times[0]*1000.0/10.0,times[1]*1000.0/10.0);
    }
    eprintln!("render equivalence: {cases} real-model GPU pixel comparisons passed");
}

/// Background model loading: `request` stages a model directory on its own thread; `load`
/// uploads it when it's needed, waiting only for whatever reading is still left (or loading
/// it on the spot if it was never requested).
#[derive(Default)]
pub struct Prefetch {
    pending: std::collections::HashMap<std::path::PathBuf, std::thread::JoinHandle<Option<Staged>>>,
    warming: Option<(std::path::PathBuf, std::pin::Pin<Box<dyn std::future::Future<Output=AnimModel>>>)>,
}

impl Prefetch {
    fn can_request(&self,dir:&Path)->bool{
        self.pending.len()+usize::from(self.warming.is_some())<4&&!self.pending.contains_key(dir)
            &&self.warming.as_ref().is_none_or(|(path,_)|path!=dir)
    }

    pub fn request(&mut self, dir: std::path::PathBuf) {
        // Completed workers retain their decoded images until consumed, so the
        // pending count bounds both parallel work and retained staging memory.
        if self.can_request(&dir) {
            let d = dir.clone();
            self.pending.insert(dir, std::thread::spawn(move || AnimModel::stage(&d)));
        }
    }

    /// Borrow the persistent prediction path; allocate only when admitting a job.
    pub fn request_path(&mut self,dir:&Path){if self.can_request(dir){self.request(dir.to_owned());}}

    /// Completed obsolete predictions can be dropped. Running jobs still count
    /// toward the limit until they finish; never detach workers while retargeting.
    pub fn retire(&mut self,mut relevant:impl FnMut(&Path)->bool)->usize{
        let before=self.pending.len();
        self.pending.retain(|path,worker|relevant(path)||!worker.is_finished());
        before-self.pending.len()
    }

    pub fn load(&mut self, dir: &Path) -> Option<AnimModel> {
        let _trace=crate::load_work::Trace::new("animation",dir);
        if self.warming.as_ref().is_some_and(|(path,_)|path==dir){
            let (_,mut task)=self.warming.take().unwrap();
            let mut cx=std::task::Context::from_waker(std::task::Waker::noop());
            loop{if let std::task::Poll::Ready(model)=task.as_mut().poll(&mut cx){return Some(model);}std::thread::yield_now();}
        }
        let staged = match self.pending.remove(dir) {
            Some(h) => h.join().ok().flatten(),
            None => AnimModel::stage(dir),
        };
        staged.map(AnimModel::from_staged)
    }

    pub async fn load_cooperative(&mut self,dir:&Path)->Option<AnimModel>{
        if self.warming.as_ref().is_some_and(|(path,_)|path==dir){return Some(self.warming.take().unwrap().1.await);}
        let handle=self.pending.remove(dir).unwrap_or_else(||{let path=dir.to_owned();std::thread::spawn(move||AnimModel::stage(&path))});
        while !handle.is_finished(){crate::load_work::yield_once().await;}
        let staged=handle.join().ok().flatten()?;
        Some(AnimModel::from_staged_cooperative(staged).await)
    }

    /// Advance at most one cooperative upload per frame. Disk/decode jobs are
    /// joined only when finished; the normal load path can take over any partial
    /// upload when a display is required immediately, without omitting a frame.
    pub fn advance(&mut self, directory:&Path)->Option<(std::path::PathBuf,Option<AnimModel>)>{
        self.advance_where(|path|path.parent()==Some(directory))
    }

    /// `advance` for the finished jobs `wanted` picks. An upload already in progress is only
    /// polled by a caller that wants it, so two callers never take each other's model.
    pub fn advance_where(&mut self, mut wanted:impl FnMut(&Path)->bool)->Option<(std::path::PathBuf,Option<AnimModel>)>{
        if self.warming.as_ref().is_some_and(|(path,_)|!wanted(path)){return None;}
        if self.warming.is_none(){
            let path=self.pending.iter().filter(|(path,job)|wanted(path)&&job.is_finished())
                .map(|(path,_)|path).min().cloned()?;
            let staged=self.pending.remove(&path).unwrap().join().ok().flatten();
            let Some(staged)=staged else{return Some((path,None));};
            self.warming=Some((path,Box::pin(AnimModel::from_staged_cooperative(staged))));
        }
        let (path,task)=self.warming.as_mut().unwrap();
        let mut cx=std::task::Context::from_waker(std::task::Waker::noop());
        if let std::task::Poll::Ready(model)=task.as_mut().poll(&mut cx){
            let path=path.clone();self.warming=None;Some((path,Some(model)))
        }else{None}
    }
}

pub async fn verify_prefetch(root:&Path){
    let directory=root.join("models/bloons");
    let shaders=Shaders::new();
    let target=render_target_ex(256,256,RenderTargetParams{sample_count:1,depth:true});
    let mut camera=crate::render3d::camera([0.0,0.0],256.0,256.0);
    camera.fovy=160.0;camera.render_target=Some(target.clone());
    for name in ["MoabFortified3D","BadFortified3D"]{
        let path=directory.join(name);
        for takeover in [false,true]{
            let mut loader=Prefetch::default();loader.request(path.clone());
            while !loader.pending.get(&path).unwrap().is_finished(){next_frame().await;}
            let mut prepared=if takeover{
                // Start a cooperative upload, then demand this exact model.
                match loader.advance(&directory){Some((_,model))=>model.unwrap(),None=>loader.load(&path).unwrap()}
            }else{loop{if let Some((_,model))=loader.advance(&directory){break model.unwrap();}next_frame().await;}};
            let mut reference=AnimModel::load(&path).await.unwrap();
            set_camera(&camera);clear_background(BLACK);
            reference.draw(&shaders,reference.idle_clip(),0.137,[0.0;3],0.7,0.7,false,None);
            set_default_camera();let expected=target.texture.get_texture_data();
            set_camera(&camera);clear_background(BLACK);
            prepared.draw(&shaders,prepared.idle_clip(),0.137,[0.0;3],0.7,0.7,false,None);
            set_default_camera();assert_eq!(expected.bytes,target.texture.get_texture_data().bytes,"prefetch pixels: {name} takeover={takeover}");
            assert!(expected.bytes.chunks_exact(4).any(|p|p[0]!=0||p[1]!=0||p[2]!=0));
            assert!(loader.pending.is_empty());assert!(loader.warming.is_none());
        }
    }
    eprintln!("prefetch equivalence: 4 exact GPU comparisons passed (background and immediate takeover)");
}

#[cfg(test)]mod prefetch_tests{
    use super::*;
    #[test]fn cancelled_prediction_returns_its_claim_even_after_pixels_move_into_an_upload(){
        let key=("__cancelled_prediction_claim".into(),4,true);
        assert!(crate::render3d::claim_tex(&key));
        let mut tex=StagedTex{key:key.clone(),path:Default::default(),img:Some(Image::gen_image_color(1,1,WHITE)),claimed:true};
        let pixels=tex.img.take();drop(tex);
        assert!(crate::render3d::claim_tex(&key),"a later background job must be able to decode the cancelled prediction");
        crate::render3d::release_decode_claim(&key);drop(pixels);
    }
    #[test]fn retiring_predictions_keeps_running_workers_until_they_finish(){
        let path=std::path::PathBuf::from("__obsolete_prediction");
        let barrier=std::sync::Arc::new(std::sync::Barrier::new(2));let other=barrier.clone();
        let mut p=Prefetch::default();p.pending.insert(path.clone(),std::thread::spawn(move||{other.wait();None}));
        assert_eq!(p.retire(|_|false),0);assert_eq!(p.pending.len(),1);
        barrier.wait();while !p.pending[&path].is_finished(){std::thread::yield_now();}
        assert_eq!(p.retire(|_|false),1);assert!(p.pending.is_empty());
    }
    #[test]fn obsolete_finished_predictions_free_slots_without_exceeding_the_limit(){
        let mut p=Prefetch::default();let paths:Vec<_>=(0..4).map(|i|std::path::PathBuf::from(format!("__prediction_{i}"))).collect();
        for path in &paths{p.request_path(path);}
        while p.pending.values().any(|h|!h.is_finished()){std::thread::yield_now();}
        assert_eq!(p.retire(|path|path==paths[0].as_path()),3);assert!(p.pending.contains_key(&paths[0]));
        for i in 0..8{p.request(std::path::PathBuf::from(format!("__replacement_{i}")));}
        assert_eq!(p.pending.len(),4);
    }
    #[test]fn background_advance_never_joins_a_running_worker(){
        let path=std::path::PathBuf::from("prefetch-test/model");
        let barrier=std::sync::Arc::new(std::sync::Barrier::new(2));let worker_barrier=barrier.clone();
        let mut loader=Prefetch::default();
        loader.pending.insert(path.clone(),std::thread::spawn(move||{worker_barrier.wait();None}));
        assert!(loader.advance(Path::new("prefetch-test")).is_none());
        barrier.wait();assert!(loader.load(&path).is_none());
    }
    #[test]fn posed_buffers_reuse_storage_only_after_mesh_drop(){
        POSE_POOL.with(|p|*p.borrow_mut()=PosePool::default());
        let vertices=take_pose_vertices(128);let pointer=vertices.as_ptr();
        let mesh=PosedMesh{vertices,indices:std::sync::Arc::from([0,1,2]),texture:None,cull:CullFace::Nothing};
        let other=take_pose_vertices(128);assert_ne!(pointer,other.as_ptr());
        drop(mesh);let reused=take_pose_vertices(128);assert_eq!(pointer,reused.as_ptr());assert!(reused.is_empty());
        recycle_pose_vertices(reused);recycle_pose_vertices(other);
    }
    #[test]fn posed_buffer_cache_has_a_hard_byte_and_entry_limit(){
        POSE_POOL.with(|p|*p.borrow_mut()=PosePool::default());
        for _ in 0..300{recycle_pose_vertices(Vec::with_capacity(4096));}
        POSE_POOL.with(|p|{let p=p.borrow();assert!(p.bytes<=POSE_POOL_BYTES);assert!(p.entries<=256);assert_eq!(p.bytes,p.buffers.iter().flatten().map(|v|v.capacity()*std::mem::size_of::<Vertex>()).sum::<usize>());});
    }
    #[test]fn identical_animation_payloads_share_without_changing_sampling(){
        let bytes=[1,2,3,4,5,6,127,0,129,0,11,12,13,14,15,16,64,63,192,0];let bounds=Some(([-2.0,3.0,4.0],[8.0,9.0,10.0]));
        let a=shared_frames(&bytes,bounds);let b=shared_frames(&bytes,bounds);
        assert!(std::sync::Arc::ptr_eq(&a,&b));
        let decoded=Frames::from_q(&bytes,bounds.unwrap().0,bounds.unwrap().1);
        for blend in [0.0,0.25,0.37,0.75,1.0]{assert_eq!(a.lerp(0,1,blend),decoded.lerp(0,1,blend));}
        let different=shared_frames(&bytes,Some(([0.0;3],[1.0;3])));
        assert!(!std::sync::Arc::ptr_eq(&a,&different));assert_ne!(a.lerp(0,0,0.0),different.lerp(0,0,0.0));
        let mut changed=bytes;changed[0]=9;assert!(!std::sync::Arc::ptr_eq(&a,&shared_frames(&changed,bounds)));
    }
    #[test]fn repeated_frames_share_memory_with_exact_interpolation(){
        let a=[1,2,3,4,5,6,127,0,129,0,11,12,13,14,15,16,64,63,192,0];
        let mut b=a;b[0]=99;
        let source:Vec<u8>=[a,a,a,b,a,b,a,a].into_iter().flatten().collect();
        let direct=Frames::from_q(&source,[-2.0;3],[7.0;3]);
        let compact=shared_frames_for_model(&source,Some(([-2.0;3],[7.0;3])),2);
        assert_eq!(compact.q.len(),4);
        assert!(compact.frame_bases.is_some());
        for f0 in 0..8{for f1 in 0..8{for v in 0..2{for u in [0.0,0.125,0.37,0.5,1.0]{
            assert_eq!(direct.lerp(f0*2+v,f1*2+v,u),compact.lerp(compact.frame_base(f0,2)+v,compact.frame_base(f1,2)+v,u));
        }}}}
    }
    #[test]fn offline_quantization_matches_the_previous_float_runtime(){
        let values:Vec<f32>=(0..1200).map(|i|(i as f32*0.17).sin()*40.0).collect();
        let source:Vec<u8>=values.iter().flat_map(|x|x.to_le_bytes()).collect();
        let mut bytes=Vec::new();let (lo,hi,hash)=write_runtime_quantized(&source,&mut bytes).unwrap();
        assert_eq!(hash,blake3::hash(&bytes));
        let direct=Frames::from_f32(&source);let q=Frames::from_q(&bytes,lo,hi);
        let mut reference_lo=[f32::MAX;3];let mut reference_hi=[f32::MIN;3];
        for c in values.chunks_exact(6){for k in 0..3{reference_lo[k]=reference_lo[k].min(c[k]);reference_hi[k]=reference_hi[k].max(c[k]);}}
        assert_eq!(lo,reference_lo);assert_eq!(hi,reference_hi);
        let span:[f32;3]=[0,1,2].map(|k|(hi[k]-lo[k]).max(1e-9));
        for (i,c) in values.chunks_exact(6).enumerate(){
            for k in 0..3{assert_eq!(q.q[i].p[k],(((c[k]-lo[k])/span[k])*65535.0).round().clamp(0.0,65535.0) as u16);}
            for k in 0..3{assert_eq!(q.q[i].n[k],(c[k+3].clamp(-1.0,1.0)*127.0).round() as i8);}
            for u in [0.0,0.37,1.0]{assert_eq!(direct.lerp(i,(i+1)%q.q.len(),u),q.lerp(i,(i+1)%q.q.len(),u));}
        }
    }
    #[test]fn changing_frames_keep_the_direct_layout(){
        let source:Vec<u8>=(0..40).collect();
        let compact=shared_frames_for_model(&source,Some(([0.0;3],[1.0;3])),2);
        assert!(compact.frame_bases.is_none());
        assert_eq!(compact.frame_base(1,2),2);
    }
    #[test]fn shared_animation_cache_does_not_keep_unused_frames_alive(){
        let a=shared_frames(&[99,87,65,43,21,9,12,23,34,0],Some(([12.0;3],[34.0;3])));
        let weak=std::sync::Arc::downgrade(&a);drop(a);assert!(weak.upgrade().is_none());
    }
    #[test]fn concurrent_staging_reuses_one_animation_allocation(){
        let handles:Vec<_>=(0..8).map(|_|std::thread::spawn(||shared_frames(&[78,56,34,12,1,2,3,4,5,0],Some(([45.0;3],[67.0;3]))))).collect();
        let frames:Vec<_>=handles.into_iter().map(|h|h.join().unwrap()).collect();
        assert!(frames.iter().all(|f|std::sync::Arc::ptr_eq(&frames[0],f)));
    }
    #[test]
    #[ignore="requires an unconverted local float animation"]
    fn local_float_representation(){
        let dir=std::env::var_os("RRBTD6_FLOAT_FIXTURE").unwrap();let path=std::path::Path::new(&dir);
        let meta:serde_json::Value=serde_json::from_slice(&std::fs::read(path.join("meta.json")).unwrap()).unwrap();
        assert!(meta.get("quant").is_none());
        let count=meta["anims"].as_array().unwrap().iter().map(|a|a["offset"].as_u64().unwrap()+a["frames"].as_u64().unwrap()).max().unwrap();
        let source=crate::animation_storage::read(path,"anim.bin",count*meta["vertex_count"].as_u64().unwrap()*24).unwrap();
        let start=std::time::Instant::now();let direct=Frames::from_f32(&source);let old=start.elapsed();
        let mut bytes=Vec::new();let (lo,hi,_)=write_runtime_quantized(&source,&mut bytes).unwrap();
        let start=std::time::Instant::now();let canonical=Frames::from_q(&bytes,lo,hi);let new=start.elapsed();
        assert_eq!(direct.q.len(),canonical.q.len());assert_eq!(direct.lo,canonical.lo);assert_eq!(direct.step,canonical.step);
        for (a,b) in direct.q.iter().zip(&canonical.q){assert_eq!(a.p,b.p);assert_eq!(a.n,b.n);}
        eprintln!("Float representation: {} -> {} bytes decoded; conversion {:.2} -> {:.2} ms; every runtime position/normal exact",source.len(),bytes.len(),old.as_secs_f64()*1000.0,new.as_secs_f64()*1000.0);
    }
    #[test]
    #[ignore="requires local MonkeyVillage assets"]
    fn local_repeated_frame_ram(){
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/models/MonkeyVillage");
        let meta:serde_json::Value=serde_json::from_slice(&std::fs::read(path.join("meta.json")).unwrap()).unwrap();
        let nverts=meta["vertex_count"].as_u64().unwrap() as usize;
        let count=meta["anims"].as_array().unwrap().iter().map(|a|a["offset"].as_u64().unwrap()+a["frames"].as_u64().unwrap()).max().unwrap() as usize;
        let source=crate::animation_storage::read(&path,"anim_q.bin",(count*nverts*10) as u64).unwrap();
        let bound=|k:&str|[0,1,2].map(|i|meta["quant"][k][i].as_f64().unwrap() as f32);
        let direct=Frames::from_q(&source,bound("min"),bound("max"));
        let compact=shared_frames_for_model(&source,Some((bound("min"),bound("max"))),nverts);
        for frame in 0..count{for v in 0..nverts{for u in [0.0,0.37,1.0]{
            let next=(frame+1)%count;
            assert_eq!(direct.lerp(frame*nverts+v,next*nverts+v,u),compact.lerp(compact.frame_base(frame,nverts)+v,compact.frame_base(next,nverts)+v,u));
        }}}
        let before=direct.q.len()*std::mem::size_of::<QVert>();
        let after=compact.q.len()*std::mem::size_of::<QVert>()+compact.frame_bases.as_ref().map_or(0,|x|x.len()*std::mem::size_of::<usize>());
        assert!(after<before);
        eprintln!("Village animation RAM: {before} -> {after} bytes; all frames/vertices and three interpolation weights exact");
    }
    #[test]
    #[ignore="requires local exported Desperado tier assets"]
    fn shared_exported_animations(){
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/models/Desperado/tiers");
        let frames:Vec<_>=["500","501","502","510","520"].into_iter().map(|tier|{
            let path=root.join(format!("{tier}-Desperado"));
            let meta:serde_json::Value=serde_json::from_slice(&std::fs::read(path.join("meta.json")).unwrap()).unwrap();
            let bounds=|key:&str|[0,1,2].map(|i|meta["quant"][key][i].as_f64().unwrap() as f32);
            shared_frames(&crate::animation_storage::read(&path,"anim_q.bin",meta["anims"].as_array().unwrap().iter().map(|a|a["offset"].as_u64().unwrap()+a["frames"].as_u64().unwrap()).max().unwrap()*meta["vertex_count"].as_u64().unwrap()*10).unwrap(),Some((bounds("min"),bounds("max"))))
        }).collect();
        assert!(frames.iter().all(|f|std::sync::Arc::ptr_eq(&frames[0],f)));
        let bytes=frames[0].q.len()*std::mem::size_of::<QVert>();
        eprintln!("Identical exported animations: 5 models share {:.1} MiB, avoiding {:.1} MiB of copies",bytes as f64/1048576.0,4.0*bytes as f64/1048576.0);
    }
    #[test]fn finished_workers_still_count_toward_the_staging_limit(){
        let mut p=Prefetch::default();
        let paths:Vec<_>=(0..16).map(|i|std::path::PathBuf::from(format!("__missing_prefetch_test_{i}"))).collect();
        for path in &paths{p.request(path.clone());}
        assert_eq!(p.pending.len(),4);
        for path in paths{assert!(p.load(&path).is_none());}
        assert!(p.pending.is_empty());
    }
}

#[cfg(test)]
mod state_clip_tests {
    use super::*;
    /// Models re-exported 2026-11-17 for their missing state clips (VISUALS.md): each stages from
    /// disk, every state names a clip it has, and state_flags.json has one entry per state.
    #[test]
    fn reexported_models_have_every_state_clip() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/models");
        if !root.exists() {
            return;
        }
        let dirs = [
            "Druid/tiers/HeartOfVengeance",
            "Druid/tiers/301-Druid",
            "air/011-HeliPilot",
            "BananaFarmerPro/tiers/BananaFarmerPro010",
            "Desperado/tiers/000-Desperado",
            "Desperado/tiers/030-Desperado",
            "Skywarden/tiers/SkyWarden140",
            "BombShooter/tiers/BOMBParagonLvl3",
            "DartlingGunner/tiers/031-DartlingGunner",
            "air/003-Bloonscrapper",
            "air/004-Bloonscrapper",
            "air/005-Bloonscrapper",
        ];
        for d in dirs {
            let st = AnimModel::stage(&root.join(d)).unwrap_or_else(|| panic!("{d} doesn't stage"));
            assert!(!st.states.is_empty(), "{d}: no states.json");
            for s in st.states.iter().flatten() {
                assert!(st.clips.iter().any(|c| &c.name == s), "{d}: state clip {s:?} missing");
            }
            assert_eq!(st.state_flags.len(), st.states.len(), "{d}: state_flags.json");
        }
    }
}

#[cfg(test)]
mod spin_tests {
    /// spin.json (tools/assets/export_spin.py) reaches the staged parts: a Chinook's two rotors
    /// turn (the rear one backwards), its body doesn't. Skipped without the local assets.
    #[test]
    fn heli_rotors_are_staged_spinning() {
        let dir = crate::root().join("models/air/041-HeliPilot");
        if !dir.join("spin.json").exists() {
            eprintln!("skipped: no {}", dir.display());
            return;
        }
        let st = super::AnimModel::stage(&dir).expect("stages");
        let spins: Vec<Option<(f32, f32)>> = st.parts.iter().map(|p| p.spin).collect();
        let rps: Vec<f32> = spins.iter().flatten().map(|s| s.0).collect();
        assert!(rps.contains(&2.0) && rps.contains(&-2.0), "{spins:?}");
        assert!(spins.iter().any(|s| s.is_none()), "the body doesn't spin: {spins:?}");
    }
}

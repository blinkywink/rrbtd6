//! Legacy module, code should be either removed or moved to different modules

use miniquad::*;

pub use miniquad::{FilterMode, TextureId as MiniquadTexture, UniformDesc};

use crate::{color::Color, logging::warn, telemetry, texture::Texture2D, tobytes::ToBytes, Error};

use std::collections::BTreeMap;

pub(crate) use crate::models::Vertex;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawMode {
    Triangles,
    Lines,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlPipeline(usize);

thread_local! {
    /// (rrbtd6) (draw calls, vertices, flushes) since the last `take_draw_stats`.
    pub static DRAW_STATS: std::cell::Cell<(usize, usize, usize)> = const { std::cell::Cell::new((0, 0, 0)) };
}

thread_local! {
    /// (rrbtd6) Draw calls started under each tag (`set_draw_tag`) since `take_draw_tags`.
    static DRAW_TAG: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
    static DRAW_TAGS: std::cell::RefCell<Vec<(&'static str, usize)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// (rrbtd6) Names the part of the frame the next draw calls belong to (diagnostics).
pub fn set_draw_tag(tag: &'static str) {
    DRAW_TAG.with(|t| t.set(tag));
}

/// (rrbtd6) Draw calls started per tag since the last call.
pub fn take_draw_tags() -> Vec<(&'static str, usize)> {
    DRAW_TAGS.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

fn count_draw_tag() {
    let tag = DRAW_TAG.with(|t| t.get());
    DRAW_TAGS.with(|t| {
        let mut t = t.borrow_mut();
        match t.iter_mut().find(|e| e.0 == tag) {
            Some(e) => e.1 += 1,
            None => t.push((tag, 1)),
        }
    });
}

static PIPELINE_BREAK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// (rrbtd6) Whether every pipeline switch ends the current batch (macroquad's own behaviour; off:
/// calls merge when their state matches). For comparing the two.
pub fn set_pipeline_break(on: bool) {
    PIPELINE_BREAK.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// (rrbtd6) Returns and resets the draw counters.
pub fn take_draw_stats() -> (usize, usize, usize) {
    DRAW_STATS.with(|c| c.replace((0, 0, 0)))
}

struct DrawCall {
    vertices_count: usize,
    indices_count: usize,
    vertices_start: usize,
    indices_start: usize,

    clip: Option<(i32, i32, i32, i32)>,
    viewport: Option<(i32, i32, i32, i32)>,
    texture: Option<miniquad::TextureId>,

    model: glam::Mat4,

    draw_mode: DrawMode,
    pipeline: GlPipeline,
    uniforms: Option<Vec<u8>>,
    render_pass: Option<RenderPass>,
    capture: bool,
    /// (rrbtd6) An instanced draw: a static mesh (vertex, index buffers, index count) placed per
    /// instance by `inst_shader` (position + yaw cos / sin), in this call's place in the order.
    instanced: Option<(miniquad::BufferId, miniquad::BufferId, i32, Vec<[f32; 8]>)>,
}

impl DrawCall {
    const fn new(
        texture: Option<miniquad::TextureId>,
        model: glam::Mat4,
        draw_mode: DrawMode,
        pipeline: GlPipeline,
        uniforms: Option<Vec<u8>>,
        render_pass: Option<RenderPass>,
    ) -> DrawCall {
        DrawCall {
            vertices_start: 0,
            indices_start: 0,
            vertices_count: 0,
            indices_count: 0,
            viewport: None,
            clip: None,
            texture,
            model,
            draw_mode,
            pipeline,
            uniforms,
            render_pass,
            capture: false,
            instanced: None,
        }
    }
}

/// (rrbtd6) The default triangles shader with a per-instance placement: as `render3d::Model::draw_at`
/// on the CPU (z negated, turned by yaw about +y, offset, then `gl` negates z back).
mod inst_shader {
    pub const VERTEX: &str = r#"#version 100
    attribute vec3 position;
    attribute vec2 texcoord;
    attribute vec4 color0;
    attribute vec4 normal;
    attribute vec4 inst0;
    attribute vec4 inst1;

    varying lowp vec2 uv;
    varying lowp vec4 color;

    uniform mat4 Model;
    uniform mat4 Projection;

    void main() {
        float x = position.x;
        float z = -position.z;
        float rx = x * inst1.x + z * inst1.y;
        float rz = -x * inst1.y + z * inst1.x;
        vec3 p = vec3(rx + inst0.x, position.y + inst0.y, -(rz + inst0.z));
        gl_Position = Projection * Model * vec4(p, 1);
        color = color0 / 255.0;
        uv = texcoord;
    }"#;

    #[repr(C)]
    pub struct Uniforms {
        pub projection: [f32; 16],
        pub model: [f32; 16],
    }
}

struct MagicSnapshotter {
    pipeline: Pipeline,
    bindings: Bindings,
    pass: Option<RenderPass>,

    screen_texture: Option<miniquad::TextureId>,
}

mod snapshotter_shader {
    use miniquad::{ShaderMeta, UniformBlockLayout};

    pub const VERTEX: &str = r#"#version 100
    attribute vec2 position;
    attribute vec2 texcoord;

    varying lowp vec2 uv;

    void main() {
        gl_Position = vec4(position, 0, 1);
        uv = texcoord;
    }"#;

    pub const FRAGMENT: &str = r#"#version 100
    precision mediump float;
    varying lowp vec2 uv;

    uniform sampler2D Texture;

    void main() {
        gl_FragColor = texture2D(Texture, uv);
    }"#;

    pub const METAL: &str = r#"#include <metal_stdlib>
    using namespace metal;

    struct Vertex
    {
        float2 position    [[attribute(0)]];
        float2 texcoord    [[attribute(1)]];
    };

    struct RasterizerData
    {
        float4 position [[position]];
        float2 uv [[user(locn1)]];
    };

    vertex RasterizerData vertexShader(Vertex v [[stage_in]])
    {
        RasterizerData out;

        out.position = float4(v.position, 0, 1);
        out.uv = v.texcoord;

        return out;
    }

    fragment float4 fragmentShader(RasterizerData in [[stage_in]], texture2d<float> tex [[texture(0)]], sampler texSmplr [[sampler(0)]])
    {
        return tex.sample(texSmplr, in.uv);
    }"#;

    pub fn meta() -> ShaderMeta {
        ShaderMeta {
            images: vec!["Texture".to_string()],
            uniforms: UniformBlockLayout { uniforms: vec![] },
        }
    }
}

impl MagicSnapshotter {
    fn new(ctx: &mut dyn RenderingBackend) -> MagicSnapshotter {
        let shader = ctx
            .new_shader(
                match ctx.info().backend {
                    Backend::OpenGl => ShaderSource::Glsl {
                        vertex: snapshotter_shader::VERTEX,
                        fragment: snapshotter_shader::FRAGMENT,
                    },
                    Backend::Metal => ShaderSource::Msl {
                        program: snapshotter_shader::METAL,
                    },
                },
                snapshotter_shader::meta(),
            )
            .unwrap_or_else(|e| panic!("Failed to load shader: {e}"));

        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("position", VertexFormat::Float2),
                VertexAttribute::new("texcoord", VertexFormat::Float2),
            ],
            shader,
            PipelineParams::default(),
        );

        #[rustfmt::skip]
        let vertices: [f32; 16] = [
             -1.0, -1.0, 0., 0.,
             1.0, -1.0, 1., 0. ,
             1.0,  1.0, 1., 1. ,
            -1.0,  1.0, 0., 1. ,
        ];
        let vertex_buffer = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&vertices),
        );

        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let index_buffer = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );

        let bindings = Bindings {
            vertex_buffers: vec![vertex_buffer],
            index_buffer,
            images: vec![ctx.new_texture_from_rgba8(1, 1, &[0, 0, 0, 0])],
        };

        MagicSnapshotter {
            pipeline,
            bindings,
            pass: None,
            screen_texture: None,
        }
    }

    fn snapshot(&mut self, ctx: &mut dyn RenderingBackend, camera_render_pass: Option<RenderPass>) {
        if let Some(camera_render_pass) = camera_render_pass {
            let texture = ctx.render_pass_texture(camera_render_pass);
            if self.pass.is_none() {
                let miniquad::TextureParams {
                    width,
                    height,
                    format,
                    ..
                } = ctx.texture_params(texture);
                let color_img = ctx.new_render_texture(TextureParams {
                    width,
                    height,
                    format,
                    ..Default::default()
                });

                self.pass = Some(ctx.new_render_pass(color_img, None));
                self.screen_texture = Some(color_img);
            }

            if self.bindings.images.len() == 0 {
                self.bindings.images.push(texture);
            } else {
                self.bindings.images[0] = texture;
            }
            ctx.begin_pass(
                Some(self.pass.unwrap()),
                PassAction::clear_color(1.0, 0.0, 1.0, 1.),
            );
            ctx.apply_pipeline(&self.pipeline);
            ctx.apply_bindings(&self.bindings);
            ctx.draw(0, 6, 1);
            ctx.end_render_pass();
        } else {
            let (screen_width, screen_height) = miniquad::window::screen_size();
            if self.screen_texture.is_none()
                || self
                    .screen_texture
                    .map(|t| {
                        let (w, h) = ctx.texture_size(t);
                        w != screen_width as _ || h != screen_height as _
                    })
                    .unwrap_or(false)
            {
                self.screen_texture = Some(ctx.new_render_texture(TextureParams {
                    width: screen_width as _,
                    height: screen_height as _,
                    ..Default::default()
                }));
            }

            let texture = self.screen_texture.unwrap();
            Texture2D::unmanaged(texture).grab_screen();
        }
    }
}

struct GlState {
    texture: Option<miniquad::TextureId>,
    draw_mode: DrawMode,
    clip: Option<(i32, i32, i32, i32)>,
    viewport: Option<(i32, i32, i32, i32)>,
    model_stack: Vec<glam::Mat4>,
    pipeline: Option<GlPipeline>,
    depth_test_enable: bool,

    break_batching: bool,
    snapshotter: MagicSnapshotter,

    render_pass: Option<RenderPass>,
    capture: bool,
}

impl GlState {
    fn model(&self) -> glam::Mat4 {
        *self.model_stack.last().unwrap()
    }
}

#[derive(Clone, Debug)]
struct Uniform {
    name: String,
    uniform_type: UniformType,
    byte_offset: usize,
    byte_size: usize,
}

#[derive(Clone)]
struct PipelineExt {
    pipeline: miniquad::Pipeline,
    shader: miniquad::ShaderId,
    wants_screen_texture: bool,
    uniforms: Vec<Uniform>,
    uniforms_data: Vec<u8>,
    textures: Vec<String>,
    textures_data: BTreeMap<String, MiniquadTexture>,
}

impl PipelineExt {
    fn set_uniform<T>(&mut self, name: &str, uniform: T) {
        let uniform_meta = self.uniforms.iter().find(
            |Uniform {
                 name: uniform_name, ..
             }| uniform_name == name,
        );
        if uniform_meta.is_none() {
            warn!("Trying to set non-existing uniform: {}", name);
            return;
        }
        let uniform_meta = uniform_meta.unwrap();
        let uniform_format = uniform_meta.uniform_type;
        let uniform_byte_size = uniform_format.size();
        let uniform_byte_offset = uniform_meta.byte_offset;

        if size_of::<T>() != uniform_byte_size {
            warn!(
                "Trying to set uniform {} sized {} bytes value of {} bytes",
                name,
                uniform_byte_size,
                size_of::<T>()
            );
            return;
        }
        if uniform_byte_size != uniform_meta.byte_size {
            warn!("set_uniform do not support uniform arrays");
            return;
        }
        macro_rules! transmute_uniform {
            ($uniform_size:expr, $byte_offset:expr, $n:expr) => {
                if $uniform_size == $n {
                    let data: [u8; $n] = unsafe { std::mem::transmute_copy(&uniform) };

                    for i in 0..$uniform_size {
                        self.uniforms_data[$byte_offset + i] = data[i];
                    }
                }
            };
        }
        transmute_uniform!(uniform_byte_size, uniform_byte_offset, 4);
        transmute_uniform!(uniform_byte_size, uniform_byte_offset, 8);
        transmute_uniform!(uniform_byte_size, uniform_byte_offset, 12);
        transmute_uniform!(uniform_byte_size, uniform_byte_offset, 16);
        transmute_uniform!(uniform_byte_size, uniform_byte_offset, 64);
    }

    fn set_uniform_array<T: ToBytes>(&mut self, name: &str, uniform: &[T]) {
        let uniform_meta = self.uniforms.iter().find(
            |Uniform {
                 name: uniform_name, ..
             }| uniform_name == name,
        );
        if uniform_meta.is_none() {
            warn!("Trying to set non-existing uniform: {}", name);
            return;
        }
        let uniform_meta = uniform_meta.unwrap();
        let uniform_byte_size = uniform_meta.byte_size;
        let uniform_byte_offset = uniform_meta.byte_offset;

        let data = uniform.to_bytes();
        if data.len() != uniform_byte_size {
            warn!(
                "Trying to set uniform {} sized {} bytes value of {} bytes",
                name,
                uniform_byte_size,
                size_of::<T>()
            );
            return;
        }
        for i in 0..uniform_byte_size {
            self.uniforms_data[uniform_byte_offset + i] = data[i];
        }
    }
}

/// (rrbtd6) The most vertices one draw call can hold: its indices are u16.
const MAX_U16_VERTICES: usize = 65536;

/// (rrbtd6) A warning logged once per message (things that used to panic, now skipped, can
/// otherwise repeat every frame).
pub(crate) fn warn_once(message: &'static str) {
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&message) {
        seen.push(message);
        eprintln!("macroquad: {message}");
    }
}

struct PipelinesStorage {
    pipelines: Vec<Option<PipelineExt>>,
    pipelines_amount: usize,
    /// (rrbtd6) Pipelines whose Material was dropped: freed after the next flush, so a draw call
    /// queued with one earlier in the frame still finds it (a dropped material used to panic the
    /// flush, or hand its slot to a new material mid-frame).
    pending_delete: Vec<GlPipeline>,
}

impl PipelinesStorage {
    // RustTD6: no fixed limit (was 32): one pipeline per distinct effect shader and material, and a
    // long co-op match ran out ("Pipelines amount exceeded"). The list grows as needed.
    const TRIANGLES_PIPELINE: GlPipeline = GlPipeline(0);
    const LINES_PIPELINE: GlPipeline = GlPipeline(1);
    const TRIANGLES_DEPTH_PIPELINE: GlPipeline = GlPipeline(2);
    const LINES_DEPTH_PIPELINE: GlPipeline = GlPipeline(3);

    fn new(ctx: &mut dyn RenderingBackend) -> PipelinesStorage {
        let shader = ctx
            .new_shader(
                match ctx.info().backend {
                    Backend::OpenGl => ShaderSource::Glsl {
                        vertex: shader::VERTEX,
                        fragment: shader::FRAGMENT,
                    },
                    Backend::Metal => ShaderSource::Msl {
                        program: shader::METAL,
                    },
                },
                shader::meta(),
            )
            .unwrap_or_else(|e| panic!("Failed to load shader: {e}"));

        let params = PipelineParams {
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        };

        let mut storage = PipelinesStorage {
            pipelines: Vec::new(),
            pipelines_amount: 0,
            pending_delete: Vec::new(),
        };

        let triangles_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                primitive_type: PrimitiveType::Triangles,
                ..params
            },
            false,
            vec![],
            vec![],
        );
        assert_eq!(triangles_pipeline, Self::TRIANGLES_PIPELINE);

        let lines_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                primitive_type: PrimitiveType::Lines,
                ..params
            },
            false,
            vec![],
            vec![],
        );
        assert_eq!(lines_pipeline, Self::LINES_PIPELINE);

        let triangles_depth_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                depth_write: true,
                depth_test: Comparison::LessOrEqual,
                primitive_type: PrimitiveType::Triangles,
                ..params
            },
            false,
            vec![],
            vec![],
        );
        assert_eq!(triangles_depth_pipeline, Self::TRIANGLES_DEPTH_PIPELINE);

        let lines_depth_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                depth_write: true,
                depth_test: Comparison::LessOrEqual,
                primitive_type: PrimitiveType::Lines,
                ..params
            },
            false,
            vec![],
            vec![],
        );
        assert_eq!(lines_depth_pipeline, Self::LINES_DEPTH_PIPELINE);

        storage
    }

    fn make_pipeline(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        shader: ShaderId,
        params: PipelineParams,
        wants_screen_texture: bool,
        mut uniforms: Vec<UniformDesc>,
        textures: Vec<String>,
    ) -> GlPipeline {
        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("position", VertexFormat::Float3),
                VertexAttribute::new("texcoord", VertexFormat::Float2),
                VertexAttribute::new("color0", VertexFormat::Byte4),
                VertexAttribute::new("normal", VertexFormat::Float4),
            ],
            shader,
            params,
        );

        let id = match self.pipelines.iter().position(|p| p.is_none()) {
            Some(free) => free,
            None => {
                self.pipelines.push(None);
                self.pipelines.len() - 1
            }
        };

        let mut max_offset = 0;

        for (name, kind) in shader::uniforms().into_iter().rev() {
            uniforms.insert(0, UniformDesc::new(name, kind));
        }

        let uniforms = uniforms
            .iter()
            .scan(0, |offset, uniform| {
                let byte_size = uniform.uniform_type.size() * uniform.array_count;
                let uniform = Uniform {
                    name: uniform.name.clone(),
                    uniform_type: uniform.uniform_type,
                    byte_size,
                    byte_offset: *offset,
                };
                *offset += byte_size;
                max_offset = *offset;

                Some(uniform)
            })
            .collect();

        self.pipelines[id] = Some(PipelineExt {
            pipeline,
            shader,
            wants_screen_texture,
            uniforms,
            uniforms_data: vec![0; max_offset],
            textures,
            textures_data: BTreeMap::new(),
        });
        self.pipelines_amount += 1;

        GlPipeline(id)
    }

    const fn get(&self, draw_mode: DrawMode, depth_enabled: bool) -> GlPipeline {
        match (draw_mode, depth_enabled) {
            (DrawMode::Triangles, false) => Self::TRIANGLES_PIPELINE,
            (DrawMode::Triangles, true) => Self::TRIANGLES_DEPTH_PIPELINE,
            (DrawMode::Lines, false) => Self::LINES_PIPELINE,
            (DrawMode::Lines, true) => Self::LINES_DEPTH_PIPELINE,
        }
    }

    /// (rrbtd6) None for a pipeline that no longer exists (was a panic).
    fn get_quad_pipeline_mut(&mut self, pip: GlPipeline) -> Option<&mut PipelineExt> {
        self.pipelines.get_mut(pip.0).and_then(Option::as_mut)
    }

    fn delete_pipeline(&mut self, pip: GlPipeline) {
        // The four built-in pipelines are never freed.
        if pip.0 > Self::LINES_DEPTH_PIPELINE.0 && !self.pending_delete.contains(&pip) {
            self.pending_delete.push(pip);
        }
    }

    /// Frees the pipelines deleted since the last flush (and their GPU objects: each material
    /// pipeline has a shader of its own).
    fn free_pending(&mut self, ctx: &mut dyn RenderingBackend) {
        for pip in std::mem::take(&mut self.pending_delete) {
            if let Some(p) = self.pipelines.get_mut(pip.0).and_then(Option::take) {
                ctx.delete_pipeline(p.pipeline);
                ctx.delete_shader(p.shader);
                self.pipelines_amount -= 1;
            }
        }
    }
}

pub struct QuadGl {
    pipelines: PipelinesStorage,

    draw_calls: Vec<DrawCall>,
    draw_calls_bindings: Vec<Bindings>,
    draw_calls_count: usize,
    /// (rrbtd6) Instancing pipelines (no depth, depth) and per-call instance stream buffers.
    inst_pipelines: Option<[miniquad::Pipeline; 2]>,
    inst_buffers: Vec<(miniquad::BufferId, usize)>,
    /// (rrbtd6) Each draw call's buffers' (vertex, index) capacity: grown to what the calls using
    /// that slot hold, not max_vertices / max_indices up front (~400 KB a slot, hundreds of slots:
    /// ~100 MB of GPU buffers mostly empty, and copies of them the driver keeps while in use).
    /// RRBTD6_FULL_DRAW_BUFFERS: every slot at the maximum, as before.
    bind_caps: Vec<(usize, usize)>,
    state: GlState,
    start_time: f64,

    pub(crate) white_texture: miniquad::TextureId,
    max_vertices: usize,
    max_indices: usize,

    batch_vertex_buffer: Vec<Vertex>,
    batch_index_buffer: Vec<u16>,
    /// (rrbtd6) The context draws instanced (`geometry_instanced` declines without it).
    instancing: bool,
}

impl QuadGl {
    pub fn new(
        ctx: &mut dyn miniquad::RenderingBackend,
        max_vertices: usize,
        max_indices: usize,
    ) -> QuadGl {
        let white_texture = ctx.new_texture_from_rgba8(1, 1, &[255, 255, 255, 255]);
        let instancing = ctx.info().features.instancing;

        QuadGl {
            instancing,
            pipelines: PipelinesStorage::new(ctx),
            state: GlState {
                clip: None,
                viewport: None,
                texture: None,
                model_stack: vec![glam::Mat4::IDENTITY],
                draw_mode: DrawMode::Triangles,
                pipeline: None,
                break_batching: false,
                depth_test_enable: false,
                snapshotter: MagicSnapshotter::new(ctx),
                render_pass: None,
                capture: false,
            },
            draw_calls: Vec::with_capacity(200),
            draw_calls_bindings: Vec::with_capacity(200),
            draw_calls_count: 0,
            inst_pipelines: None,
            inst_buffers: Vec::new(),
            bind_caps: Vec::new(),
            start_time: miniquad::date::now(),

            white_texture,
            batch_vertex_buffer: Vec::with_capacity(max_vertices),
            batch_index_buffer: Vec::with_capacity(max_indices),
            max_vertices,
            max_indices,
        }
    }

    pub fn make_pipeline(
        &mut self,
        ctx: &mut dyn miniquad::RenderingBackend,
        shader: miniquad::ShaderSource,
        params: PipelineParams,
        uniforms: Vec<UniformDesc>,
        textures: Vec<String>,
    ) -> Result<GlPipeline, Error> {
        let mut shader_meta: ShaderMeta = shader::meta();

        for uniform in &uniforms {
            shader_meta.uniforms.uniforms.push(uniform.clone());
        }

        for texture in &textures {
            // (rrbtd6) An error (was a panic): the names are reserved.
            if texture == "Texture" || texture == "_ScreenTexture" {
                return Err(Error::UnknownError(
                    "material texture names `Texture` and `_ScreenTexture` are reserved",
                ));
            }
            shader_meta.images.push(texture.clone());
        }

        let source = match shader {
            ShaderSource::Glsl { fragment, .. } => fragment,
            ShaderSource::Msl { program } => program,
        };
        let wants_screen_texture = source.contains("_ScreenTexture");
        let shader = ctx.new_shader(shader, shader_meta)?;
        Ok(self.pipelines.make_pipeline(
            ctx,
            shader,
            params,
            wants_screen_texture,
            uniforms,
            textures,
        ))
    }

    pub(crate) fn clear(&mut self, ctx: &mut dyn miniquad::RenderingBackend, color: Color) {
        let clear = PassAction::clear_color(color.r, color.g, color.b, color.a);

        if let Some(current_pass) = self.state.render_pass {
            ctx.begin_pass(Some(current_pass), clear);
        } else {
            ctx.begin_default_pass(clear);
        }
        ctx.end_render_pass();

        self.clear_draw_calls();
    }

    /// Reset only draw calls state
    pub fn clear_draw_calls(&mut self) {
        self.draw_calls_count = 0;
    }

    /// Reset internal state to known default
    pub fn reset(&mut self) {
        self.state.clip = None;
        self.state.texture = None;
        self.state.model_stack = vec![glam::Mat4::IDENTITY];

        self.draw_calls_count = 0;
    }

    pub fn draw(&mut self, ctx: &mut dyn miniquad::RenderingBackend, projection: glam::Mat4) {
        let white_texture = self.white_texture;

        static FULL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let full = *FULL.get_or_init(|| std::env::var_os("RRBTD6_FULL_DRAW_BUFFERS").is_some());
        for _ in 0..self.draw_calls.len() - self.draw_calls_bindings.len() {
            let (vcap, icap) = if full { (self.max_vertices, self.max_indices) } else { (256, 384) };
            self.bind_caps.push((vcap, icap));
            let vertex_buffer = ctx.new_buffer(
                BufferType::VertexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<Vertex>(vcap),
            );
            let index_buffer = ctx.new_buffer(
                BufferType::IndexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<u16>(icap),
            );
            let bindings = Bindings {
                vertex_buffers: vec![vertex_buffer],
                index_buffer,
                images: vec![white_texture, white_texture],
            };

            self.draw_calls_bindings.push(bindings);
        }
        assert_eq!(self.draw_calls_bindings.len(), self.draw_calls.len());
        for (k, dc) in self.draw_calls[0..self.draw_calls_count].iter().enumerate() {
            let (vcap, icap) = self.bind_caps[k];
            if dc.vertices_count > vcap {
                let cap = dc.vertices_count.next_power_of_two().min(self.max_vertices).max(dc.vertices_count);
                ctx.delete_buffer(self.draw_calls_bindings[k].vertex_buffers[0]);
                self.draw_calls_bindings[k].vertex_buffers[0] = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<Vertex>(cap));
                self.bind_caps[k].0 = cap;
            }
            if dc.indices_count > icap {
                let cap = dc.indices_count.next_power_of_two().min(self.max_indices).max(dc.indices_count);
                ctx.delete_buffer(self.draw_calls_bindings[k].index_buffer);
                self.draw_calls_bindings[k].index_buffer = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Stream, BufferSource::empty::<u16>(cap));
                self.bind_caps[k].1 = cap;
            }
        }

        // (rrbtd6) RRBTD6_DRAWSTATS: batches and vertices per flush, summed per frame by the game.
        DRAW_STATS.with(|c| {
            let (n, v, f) = c.get();
            let verts: usize = self.draw_calls[0..self.draw_calls_count].iter().map(|d| d.vertices_count).sum();
            c.set((n + self.draw_calls_count, v + verts, f + 1));
        });
        let (screen_width, screen_height) = miniquad::window::screen_size();
        let time = (miniquad::date::now() - self.start_time) as f32;
        let time = glam::vec4(time, time.sin(), time.cos(), 0.);

        // (rrbtd6) Consecutive batches into the same target share one render pass, and a pipeline
        // already applied isn't applied again: each batch still sets its viewport, scissor,
        // bindings and uniforms, so the GL state each draw sees is the same.
        // RRBTD6_NO_PASS_MERGE restores a pass per batch.
        static MERGE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let merge = *MERGE.get_or_init(|| std::env::var_os("RRBTD6_NO_PASS_MERGE").is_none());
        let mut open: Option<Option<miniquad::RenderPass>> = None;
        let mut applied: Option<GlPipeline> = None;
        let mut inst_slot = 0usize;
        if self.inst_pipelines.is_none() && self.draw_calls[0..self.draw_calls_count].iter().any(|d| d.instanced.is_some()) {
            let shader = ctx
                .new_shader(
                    miniquad::ShaderSource::Glsl { vertex: inst_shader::VERTEX, fragment: shader::FRAGMENT },
                    miniquad::ShaderMeta {
                        images: vec!["Texture".to_string()],
                        uniforms: miniquad::UniformBlockLayout {
                            uniforms: vec![
                                miniquad::UniformDesc::new("Projection", UniformType::Mat4),
                                miniquad::UniformDesc::new("Model", UniformType::Mat4),
                            ],
                        },
                    },
                )
                ;
            // (rrbtd6) A driver that can't compile it: instancing off (the game then draws
            // meshes the ordinary way from the next frame), this frame's instanced calls skipped.
            match shader {
                Ok(shader) => {
            let blend = Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            ));
            let make = |ctx: &mut dyn miniquad::RenderingBackend, depth: bool| {
                ctx.new_pipeline(
                    &[miniquad::BufferLayout::default(), miniquad::BufferLayout { step_func: miniquad::VertexStep::PerInstance, ..Default::default() }],
                    &[
                        miniquad::VertexAttribute::new("position", miniquad::VertexFormat::Float3),
                        miniquad::VertexAttribute::new("texcoord", miniquad::VertexFormat::Float2),
                        miniquad::VertexAttribute::new("color0", miniquad::VertexFormat::Byte4),
                        miniquad::VertexAttribute::new("normal", miniquad::VertexFormat::Float4),
                        miniquad::VertexAttribute::with_buffer("inst0", miniquad::VertexFormat::Float4, 1),
                        miniquad::VertexAttribute::with_buffer("inst1", miniquad::VertexFormat::Float4, 1),
                    ],
                    shader,
                    PipelineParams {
                        color_blend: blend,
                        depth_write: depth,
                        depth_test: if depth { Comparison::LessOrEqual } else { Comparison::Always },
                        primitive_type: PrimitiveType::Triangles,
                        ..Default::default()
                    },
                )
            };
            self.inst_pipelines = Some([make(ctx, false), make(ctx, true)]);
                }
                Err(e) => {
                    warn!("instanced mesh shader failed to compile ({e:?}); instancing off");
                    self.instancing = false;
                }
            }
        }
        for (dc, bindings) in self.draw_calls[0..self.draw_calls_count]
            .iter_mut()
            .zip(self.draw_calls_bindings.iter_mut())
        {
            // (rrbtd6) A pipeline that no longer exists: the call is skipped (was a panic).
            let Some(pipeline) = self.pipelines.get_quad_pipeline_mut(dc.pipeline) else {
                warn_once("a draw call's material no longer exists; skipped");
                dc.vertices_count = 0;
                dc.indices_count = 0;
                continue;
            };

            let (width, height) = if let Some(render_pass) = dc.render_pass {
                let render_texture = ctx.render_pass_texture(render_pass);
                let (width, height) = ctx.texture_size(render_texture);
                (width, height)
            } else {
                (screen_width as u32, screen_height as u32)
            };

            let keep = merge && !pipeline.wants_screen_texture && open == Some(dc.render_pass);
            if let Some((vb, ib, icount, list)) = dc.instanced.as_ref() {
                if !keep {
                    if open.take().is_some() {
                        ctx.end_render_pass();
                    }
                    if let Some(render_pass) = dc.render_pass {
                        ctx.begin_pass(Some(render_pass), PassAction::Nothing);
                    } else {
                        ctx.begin_default_pass(PassAction::Nothing);
                    }
                    open = Some(dc.render_pass);
                }
                // Its instance data, in a stream buffer of its own (grown when short).
                if self.inst_buffers.len() <= inst_slot {
                    let cap = list.len().max(64).next_power_of_two();
                    self.inst_buffers.push((ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<[f32; 8]>(cap)), cap));
                } else if self.inst_buffers[inst_slot].1 < list.len() {
                    ctx.delete_buffer(self.inst_buffers[inst_slot].0);
                    let cap = list.len().next_power_of_two();
                    self.inst_buffers[inst_slot] = (ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Stream, BufferSource::empty::<[f32; 8]>(cap)), cap);
                }
                let ibuf = self.inst_buffers[inst_slot].0;
                inst_slot += 1;
                ctx.buffer_update(ibuf, BufferSource::slice(&list[..]));
                let depth = dc.pipeline == PipelinesStorage::TRIANGLES_DEPTH_PIPELINE;
                let Some(inst) = self.inst_pipelines.as_ref() else {
                    continue;
                };
                ctx.apply_pipeline(&inst[depth as usize]);
                applied = None;
                if let Some((x, y, w, h)) = dc.viewport {
                    ctx.apply_viewport(x, y, w, h);
                } else {
                    ctx.apply_viewport(0, 0, width as i32, height as i32);
                }
                if let Some(clip) = dc.clip {
                    ctx.apply_scissor_rect(clip.0, height as i32 - (clip.1 + clip.3), clip.2, clip.3);
                } else {
                    ctx.apply_scissor_rect(0, 0, width as i32, height as i32);
                }
                ctx.apply_bindings(&Bindings {
                    vertex_buffers: vec![*vb, ibuf],
                    index_buffer: *ib,
                    images: vec![dc.texture.unwrap_or(white_texture)],
                });
                ctx.apply_uniforms(miniquad::UniformsSource::table(&inst_shader::Uniforms {
                    projection: projection.to_cols_array(),
                    model: dc.model.to_cols_array(),
                }));
                ctx.draw(0, *icount, list.len() as i32);
                if !merge {
                    ctx.end_render_pass();
                    open = None;
                }
                continue;
            }
            if !keep {
                if open.take().is_some() {
                    ctx.end_render_pass();
                }
                applied = None;
                if pipeline.wants_screen_texture {
                    self.state.snapshotter.snapshot(ctx, dc.render_pass);
                }

                if let Some(render_pass) = dc.render_pass {
                    ctx.begin_pass(Some(render_pass), PassAction::Nothing);
                } else {
                    ctx.begin_default_pass(PassAction::Nothing);
                }
                open = Some(dc.render_pass);
            }

            ctx.buffer_update(
                bindings.vertex_buffers[0],
                BufferSource::slice(
                    &self.batch_vertex_buffer
                        [dc.vertices_start..(dc.vertices_start + dc.vertices_count)],
                ),
            );
            ctx.buffer_update(
                bindings.index_buffer,
                BufferSource::slice(
                    &self.batch_index_buffer
                        [dc.indices_start..(dc.indices_start + dc.indices_count)],
                ),
            );

            bindings.images[0] = dc.texture.unwrap_or(white_texture);
            bindings.images[1] = self
                .state
                .snapshotter
                .screen_texture
                .unwrap_or(white_texture);
            bindings
                .images
                .resize(2 + pipeline.textures.len(), white_texture);

            for (pos, name) in pipeline.textures.iter().enumerate() {
                if let Some(texture) = pipeline.textures_data.get(name).copied() {
                    bindings.images[2 + pos] = texture;
                }
            }

            if applied != Some(dc.pipeline) {
                ctx.apply_pipeline(&pipeline.pipeline);
                applied = Some(dc.pipeline);
            }
            if let Some((x, y, w, h)) = dc.viewport {
                ctx.apply_viewport(x, y, w, h);
            } else {
                ctx.apply_viewport(0, 0, width as i32, height as i32);
            }
            if let Some(clip) = dc.clip {
                ctx.apply_scissor_rect(clip.0, height as i32 - (clip.1 + clip.3), clip.2, clip.3);
            } else {
                ctx.apply_scissor_rect(0, 0, width as i32, height as i32);
            }
            ctx.apply_bindings(bindings);

            if let Some(ref uniforms) = dc.uniforms {
                let n = uniforms.len().min(pipeline.uniforms_data.len());
                pipeline.uniforms_data[..n].copy_from_slice(&uniforms[..n]);
            }
            pipeline.set_uniform("Projection", projection);
            pipeline.set_uniform("Model", dc.model);
            pipeline.set_uniform("_Time", time);
            ctx.apply_uniforms_from_bytes(
                pipeline.uniforms_data.as_ptr(),
                pipeline.uniforms_data.len(),
            );
            ctx.draw(0, dc.indices_count as i32, 1);
            if !merge {
                ctx.end_render_pass();
                open = None;
            }

            if dc.capture {
                telemetry::track_drawcall(&pipeline.pipeline, bindings, dc.indices_count);
            }

            dc.vertices_count = 0;
            dc.indices_count = 0;
            dc.vertices_start = 0;
            dc.indices_start = 0;
        }
        if open.is_some() {
            ctx.end_render_pass();
        }

        self.draw_calls_count = 0;
        self.batch_index_buffer.clear();
        self.batch_vertex_buffer.clear();
        self.pipelines.free_pending(ctx);
    }

    pub(crate) fn capture(&mut self, capture: bool) {
        self.state.capture = capture;
    }

    pub fn get_projection_matrix(&self) -> glam::Mat4 {
        // get_projection_matrix is a way plugins used to get macroquad's current projection
        // back in the days when projection was a part of static batcher
        // now it is not, so here we go with this hack

        crate::get_context().projection_matrix()
    }

    pub const fn get_active_render_pass(&self) -> Option<RenderPass> {
        self.state.render_pass
    }

    pub const fn is_depth_test_enabled(&self) -> bool {
        self.state.depth_test_enable
    }

    pub fn render_pass(&mut self, render_pass: Option<RenderPass>) {
        self.state.render_pass = render_pass;
    }

    pub fn depth_test(&mut self, enable: bool) {
        self.state.depth_test_enable = enable;
    }

    pub fn texture(&mut self, texture: Option<&Texture2D>) {
        let ctx = crate::get_context();
        self.state.texture = texture.map(|t| ctx.raw_miniquad_id(&t.texture));
    }

    pub fn scissor(&mut self, clip: Option<(i32, i32, i32, i32)>) {
        self.state.clip = clip;
    }

    pub fn viewport(&mut self, viewport: Option<(i32, i32, i32, i32)>) {
        self.state.viewport = viewport;
    }

    pub fn get_viewport(&self) -> (i32, i32, i32, i32) {
        self.state.viewport.unwrap_or((
            0,
            0,
            crate::window::screen_width() as _,
            crate::window::screen_height() as _,
        ))
    }

    pub fn push_model_matrix(&mut self, matrix: glam::Mat4) {
        self.state.model_stack.push(self.state.model() * matrix);
    }

    pub fn pop_model_matrix(&mut self) {
        if self.state.model_stack.len() > 1 {
            self.state.model_stack.pop();
        }
    }

    pub fn pipeline(&mut self, pipeline: Option<GlPipeline>) {
        // (rrbtd6) No forced break: `geometry` / `geometry_instanced` already start a new call
        // when the pipeline differs from the previous call's, and `set_uniform` breaks when its
        // uniforms change. Breaking here too made every `gl_use_material(m); draw;
        // gl_use_default_material()` (each projectile / particle sprite) a call of its own, even
        // when the previous call used the same material and texture. `set_pipeline_break(true)`
        // brings it back (comparisons).
        if PIPELINE_BREAK.load(std::sync::atomic::Ordering::Relaxed) {
            self.state.break_batching = true;
        }
        self.state.pipeline = pipeline;
    }

    pub fn draw_mode(&mut self, mode: DrawMode) {
        self.state.draw_mode = mode;
    }

    pub fn geometry(&mut self, vertices: &[Vertex], indices: &[u16]) {
        // (rrbtd6) A mesh bigger than a draw call holds: the caps grow to fit it (each slot's GPU
        // buffers grow lazily in `draw`), up to what u16 indices can address (65536 vertices);
        // only past that is the mesh cut (indices then can't reach the rest anyway).
        if vertices.len() >= self.max_vertices {
            if vertices.len() > MAX_U16_VERTICES {
                warn_once("geometry(): a mesh has more vertices than u16 indices address; cut");
            }
            self.max_vertices = (vertices.len() + 1).min(MAX_U16_VERTICES);
        }
        if indices.len() >= self.max_indices {
            self.max_indices = indices.len() + 1;
        }

        let vertices = &vertices[0..self.max_vertices.min(vertices.len())];
        let indices = &indices[0..self.max_indices.min(indices.len())];

        let pip = self.state.pipeline.unwrap_or(
            self.pipelines
                .get(self.state.draw_mode, self.state.depth_test_enable),
        );

        let previous_dc_ix = if self.draw_calls_count == 0 {
            None
        } else {
            Some(self.draw_calls_count - 1)
        };
        let previous_dc = previous_dc_ix.and_then(|ix| self.draw_calls.get(ix));

        if previous_dc.map_or(true, |draw_call| {
            draw_call.texture != self.state.texture
                || draw_call.clip != self.state.clip
                || draw_call.viewport != self.state.viewport
                || draw_call.model != self.state.model()
                || draw_call.pipeline != pip
                || draw_call.render_pass != self.state.render_pass
                || draw_call.draw_mode != self.state.draw_mode
                || draw_call.vertices_count >= self.max_vertices - vertices.len()
                || draw_call.indices_count >= self.max_indices - indices.len()
                || draw_call.capture != self.state.capture
                || draw_call.instanced.is_some()
                || self.state.break_batching
        }) {
            let uniforms = self.state.pipeline.and_then(|pipeline| {
                self.pipelines
                    .get_quad_pipeline_mut(pipeline)
                    .map(|p| p.uniforms_data.clone())
            });

            if self.draw_calls_count >= self.draw_calls.len() {
                self.draw_calls.push(DrawCall::new(
                    self.state.texture,
                    self.state.model(),
                    self.state.draw_mode,
                    pip,
                    uniforms.clone(),
                    self.state.render_pass,
                ));
            }
            self.draw_calls[self.draw_calls_count].texture = self.state.texture;
            self.draw_calls[self.draw_calls_count].uniforms = uniforms;
            self.draw_calls[self.draw_calls_count].vertices_count = 0;
            self.draw_calls[self.draw_calls_count].indices_count = 0;
            self.draw_calls[self.draw_calls_count].clip = self.state.clip;
            self.draw_calls[self.draw_calls_count].viewport = self.state.viewport;
            self.draw_calls[self.draw_calls_count].model = self.state.model();
            self.draw_calls[self.draw_calls_count].pipeline = pip;
            self.draw_calls[self.draw_calls_count].render_pass = self.state.render_pass;
            self.draw_calls[self.draw_calls_count].capture = self.state.capture;
            self.draw_calls[self.draw_calls_count].instanced = None;
            self.draw_calls[self.draw_calls_count].indices_start = self.batch_index_buffer.len();
            self.draw_calls[self.draw_calls_count].vertices_start = self.batch_vertex_buffer.len();

            self.draw_calls_count += 1;
            self.state.break_batching = false;
            count_draw_tag();
        };
        let dc = &mut self.draw_calls[self.draw_calls_count - 1];

        self.batch_vertex_buffer.extend(vertices);
        self.batch_index_buffer
            .extend(indices.iter().map(|x| x.wrapping_add(dc.vertices_count as u16)));

        dc.vertices_count += vertices.len();
        dc.indices_count += indices.len();

        dc.texture = self.state.texture;
    }

    /// (rrbtd6) Queues one instance of a static mesh (`vb` / `ib`, `icount` indices) at `inst`
    /// ([x, y, z, _, cos yaw, sin yaw, _, _]), merged into the previous call when that is the same
    /// mesh under the same state. Only with the default triangles pipeline (no material): returns
    /// false otherwise and the caller draws it the ordinary way.
    pub fn geometry_instanced(
        &mut self,
        vb: miniquad::BufferId,
        ib: miniquad::BufferId,
        icount: i32,
        texture: Option<miniquad::TextureId>,
        inst: [f32; 8],
    ) -> bool {
        if !self.instancing || self.state.pipeline.is_some() || self.state.draw_mode != DrawMode::Triangles {
            return false;
        }
        let pip = self.pipelines.get(self.state.draw_mode, self.state.depth_test_enable);
        if let Some(dc) = self.draw_calls_count.checked_sub(1).and_then(|ix| self.draw_calls.get_mut(ix)) {
            if let Some((v, i, _, list)) = dc.instanced.as_mut() {
                if *v == vb
                    && *i == ib
                    && dc.texture == texture
                    && dc.clip == self.state.clip
                    && dc.viewport == self.state.viewport
                    && dc.model == self.state.model()
                    && dc.pipeline == pip
                    && dc.render_pass == self.state.render_pass
                    && dc.capture == self.state.capture
                    && !self.state.break_batching
                {
                    list.push(inst);
                    return true;
                }
            }
        }
        if self.draw_calls_count >= self.draw_calls.len() {
            self.draw_calls.push(DrawCall::new(texture, self.state.model(), self.state.draw_mode, pip, None, self.state.render_pass));
        }
        let dc = &mut self.draw_calls[self.draw_calls_count];
        dc.texture = texture;
        dc.uniforms = None;
        dc.vertices_count = 0;
        dc.indices_count = 0;
        dc.clip = self.state.clip;
        dc.viewport = self.state.viewport;
        dc.model = self.state.model();
        dc.pipeline = pip;
        dc.draw_mode = self.state.draw_mode;
        dc.render_pass = self.state.render_pass;
        dc.capture = self.state.capture;
        dc.indices_start = self.batch_index_buffer.len();
        dc.vertices_start = self.batch_vertex_buffer.len();
        let mut list = match dc.instanced.take() {
            Some((_, _, _, mut l)) => {
                l.clear();
                l
            }
            None => Vec::new(),
        };
        list.push(inst);
        dc.instanced = Some((vb, ib, icount, list));
        self.draw_calls_count += 1;
        count_draw_tag();
        self.state.break_batching = false;
        true
    }

    pub fn delete_pipeline(&mut self, pipeline: GlPipeline) {
        self.pipelines.delete_pipeline(pipeline);
    }

    pub fn set_uniform<T>(&mut self, pipeline: GlPipeline, name: &str, uniform: T) {
        self.state.break_batching = true;

        if let Some(p) = self.pipelines.get_quad_pipeline_mut(pipeline) {
            p.set_uniform(name, uniform);
        }
    }
    pub fn set_uniform_array<T: ToBytes>(
        &mut self,
        pipeline: GlPipeline,
        name: &str,
        uniform: &[T],
    ) {
        self.state.break_batching = true;

        if let Some(p) = self.pipelines.get_quad_pipeline_mut(pipeline) {
            p.set_uniform_array(name, uniform);
        }
    }

    pub fn set_texture(&mut self, pipeline: GlPipeline, name: &str, texture: Texture2D) {
        let Some(pipeline) = self.pipelines.get_quad_pipeline_mut(pipeline) else { return };
        // (rrbtd6) A texture name the material doesn't have is ignored (was a panic).
        if !pipeline.textures.iter().any(|x| x == name) {
            warn_once("set_texture: the material has no texture by that name; ignored");
            return;
        }
        let quad_texture = texture.raw_miniquad_id();
        *pipeline
            .textures_data
            .entry(name.to_owned())
            .or_insert(quad_texture) = quad_texture;
    }

    pub(crate) fn update_drawcall_capacity(
        &mut self,
        ctx: &mut dyn miniquad::RenderingBackend,
        max_vertices: usize,
        max_indices: usize,
    ) {
        self.max_vertices = max_vertices;
        self.max_indices = max_indices;
        self.draw_calls_count = 0;

        for draw_call in &mut self.draw_calls {
            draw_call.indices_start = 0;
            draw_call.vertices_start = 0;
        }
        for binding in &mut self.draw_calls_bindings {
            ctx.delete_buffer(binding.index_buffer);
            for vertex_buffer in &binding.vertex_buffers {
                ctx.delete_buffer(*vertex_buffer);
            }
            let vertex_buffer = ctx.new_buffer(
                BufferType::VertexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<Vertex>(self.max_vertices),
            );
            let index_buffer = ctx.new_buffer(
                BufferType::IndexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<u16>(self.max_indices),
            );
            *binding = Bindings {
                vertex_buffers: vec![vertex_buffer],
                index_buffer,
                images: vec![self.white_texture, self.white_texture],
            };
        }
    }
}

mod shader {
    use miniquad::{ShaderMeta, UniformBlockLayout, UniformDesc, UniformType};

    pub const VERTEX: &str = r#"#version 100
    attribute vec3 position;
    attribute vec2 texcoord;
    attribute vec4 color0;
    attribute vec4 normal;

    varying lowp vec2 uv;
    varying lowp vec4 color;

    uniform mat4 Model;
    uniform mat4 Projection;

    void main() {
        gl_Position = Projection * Model * vec4(position, 1);
        color = color0 / 255.0;
        uv = texcoord;
    }"#;

    pub const FRAGMENT: &str = r#"#version 100
    precision mediump float;
    varying lowp vec4 color;
    varying lowp vec2 uv;

    uniform sampler2D Texture;

    void main() {
        gl_FragColor = color * texture2D(Texture, uv) ;
    }"#;

    pub const METAL: &str = r#"
#include <metal_stdlib>
    using namespace metal;

    struct Uniforms
    {
        float4x4 Model;
        float4x4 Projection;
    };

    struct Vertex
    {
        float3 position    [[attribute(0)]];
        float2 texcoord    [[attribute(1)]];
        float4 color0      [[attribute(2)]];
    };

    struct RasterizerData
    {
        float4 position [[position]];
        float4 color [[user(locn0)]];
        float2 uv [[user(locn1)]];
    };

    vertex RasterizerData vertexShader(Vertex v [[stage_in]], constant Uniforms& uniforms [[buffer(0)]])
    {
        RasterizerData out;

        out.position = uniforms.Model * uniforms.Projection * float4(v.position, 1);
        out.color = v.color0 / 255.0;
        out.uv = v.texcoord;

        return out;
    }

    fragment float4 fragmentShader(RasterizerData in [[stage_in]], texture2d<float> tex [[texture(0)]], sampler texSmplr [[sampler(0)]])
    {
        return in.color * tex.sample(texSmplr, in.uv);
    }
    "#;
    pub fn uniforms() -> Vec<(&'static str, UniformType)> {
        vec![
            ("Projection", UniformType::Mat4),
            ("Model", UniformType::Mat4),
            ("_Time", UniformType::Float4),
        ]
    }

    pub fn meta() -> ShaderMeta {
        ShaderMeta {
            images: vec!["Texture".to_string(), "_ScreenTexture".to_string()],
            uniforms: UniformBlockLayout {
                uniforms: uniforms()
                    .into_iter()
                    .map(|(name, kind)| UniformDesc::new(name, kind))
                    .collect(),
            },
        }
    }
}

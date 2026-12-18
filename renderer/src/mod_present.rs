//! SPIKE: the mod presentation layer (`docs/dev/research/mod-presentation-layer.md`).
//!
//! A Wasm script may name a second, separate module in its manifest (`present`): its
//! presentation module. Each player's machine runs one instance of it here, owned by the main loop
//! and never inside `Game`, so it is never in the co-op checksum, never in a rejoin snapshot, and
//! never handed a game view. It exports one hook, `on_frame(dt)`, run once per rendered frame,
//! and may import only the presentation API below (module `rtd6_present`; anything else is
//! refused when it loads):
//! - this frame (`frame` FRAME_*), this player's live keys (`key_held`) and look,
//! - the last buffer its sim script `publish`ed (`published`),
//! - presentation output that applies this frame: the mod camera's eye (`eye`), the mod's shader
//!   data (`shader_*`, the same staging copies the sim writes), screen text (`overlay_text`) and this
//!   machine's own props and native particle effects (`prop`, `remove_prop`, `spawn_effect`: the
//!   `Layer`'s props and `Drawn::effects`, never `Runtime::props` or `game.place_fx`),
//! - `send`: bytes for its sim script, which go out with this player's next input batch
//!   (`rrbtd6_coop::ModMessage`, in `Action::ModInput`) and reach the script's `on_message` on
//!   every player at the same step.
//!
//! No `init` export: a module sets itself up on its first `on_frame` (or in a Wasm start
//! function, which runs at load with `START_FUEL`); nothing it could do earlier has any output.
use crate::mod_runtime::Runtime;
use rrbtd6_coop::ModMessage;
use std::sync::Arc;
use wasmi::{Caller, Config, Engine, ExternType, Linker, Module as WasmModule, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};

/// The Wasm import module of the presentation API (`tools/modsdk-rs/src/abi.rs`).
pub const IMPORT_MODULE: &str = "rtd6_present";
/// Every import a presentation module may have (all functions of `IMPORT_MODULE`).
pub const IMPORTS: [&str; 8] = ["shader_id",
    // What reads the game without changing it (the sim's calls of these names, read only):
    "field", "entity_get", "status_get", "query", "query_rows", "helper",
    // A line for the mod's author (`mod_log`):
    "log"];
/// A presentation module's file and memory.
pub const MAX_BYTES: usize = 1 << 20;
const MEMORY_BYTES: usize = 8 << 20;
/// Fuel per `on_frame`, and for loading (data segments and a start function).
pub const FRAME_FUEL: u64 = 200_000;
pub const START_FUEL: u64 = 1_000_000;
/// `frame` fields (abi.rs FRAME_*).
pub const FRAME_FIELDS: usize = 9;
pub const FRAME_DT: usize = 0;
#[allow(dead_code)] pub const FRAME_TIME: usize = 1;
/// The player's co-op slot (abi.rs FRAME_SLOT).
pub const FRAME_SLOT: usize = 4;
#[allow(dead_code)] pub const FRAME_STEPS_PER_SECOND: usize = 6;
/// Statuses: done, refused (bad id, size, NaN), full (this batch's messages or this frame's texts).
pub const OK: u32 = 0;
pub const INVALID: u32 = 2;
pub const FULL: u32 = 3;
/// Messages from the sim module the module has not read yet (the oldest are dropped past it).
pub const INBOX: usize = 64;
/// Screen texts a frame, and bytes per text.
pub const MAX_TEXTS: usize = 64;
const TEXT_BYTES: usize = 128;
/// An encoded query or look (`mod_wire::spec`).
const QUERY_BYTES: usize = 4096;

/// One screen text (`overlay_text`): logical pixels from the window's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Text { pub at: [f32; 2], pub text: String, pub rgb: [u8; 3], pub size: f32 }

/// The game, for `on_frame`'s reads (set by the layer for the call only).
#[derive(Clone, Copy)]
pub struct GamePtr(pub *const crate::game::Game);
impl GamePtr {
    /// The game this frame reads: the one place the layer dereferences it. (`Layer::frame` makes it from a
    /// `&Game` that outlives the module call, and the frame holding it is dropped before that call returns.)
    pub fn game(&self) -> &crate::game::Game {
        // SAFETY: see above; a frame is only ever made with a live reference and never kept past the call.
        unsafe { &*self.0 }
    }
}
/// A camera call, in order: this machine's mod camera (`mod_camera::Store`), set like the sim's
/// `camera` / `camera_reset` / `pointer_lock` commands, but local: no lockstep, no blend.
#[derive(Clone, Debug)]
pub enum CameraCall { Set(crate::mod_camera::Request), Reset, Lock(bool) }
/// Camera calls a frame (the rest are `FULL`).
pub const MAX_CAMERA_CALLS: usize = 16;

/// What `on_frame` reads this frame.
#[derive(Clone, Default)]
pub struct Frame {
    pub nums: [f64; FRAME_FIELDS], pub keys: u128, pub published: Option<Arc<[u8]>>,
    /// The game its reads (`entity_get`, `query`...) look at; none: they find nothing.
    pub game: Option<GamePtr>,
    /// The match's shader declarations and staging copies (`mod_shaders`).
    pub shaders: Option<(Arc<Vec<crate::mod_shaders::Decl>>, crate::mod_shaders::Shared)>,
}
/// What `on_frame` asked for this frame. `sent`: its messages (each at most
/// `ModMessage::MAX_BYTES`); `dropped`: `send`s refused because the batch was full; `visuals`:
/// looks and floating texts on entities (`mod_visual`), `camera`: its camera calls.
#[derive(Clone, Debug, Default)]
pub struct FrameOut { pub eye: Option<[f64; 3]>, pub texts: Vec<Text>, pub sent: Vec<Vec<u8>>, pub dropped: u32,
    pub visuals: Vec<crate::mod_visual::Op>, pub camera: Vec<CameraCall>,
    /// Props set / removed and native effects played, on this machine only (`Layer::props`, `Drawn::effects`).
    pub props: Vec<PropOp>, pub effects: Vec<Effect> }
/// A prop call of a presentation module, in order (`prop`, `remove_prop`).
#[derive(Clone, Debug, PartialEq)]
pub enum PropOp { Set(crate::mod_runtime::ModProp), Remove(String) }
/// A native particle effect to play here (`spawn_effect`): ground position, effect name, scale.
pub type Effect = ([f32; 2], String, f32);
/// Prop calls and effects a frame (the rest are `FULL`).
pub const MAX_PROP_OPS: usize = 64;
pub const MAX_EFFECTS: usize = 32;

/// The block the module shares with the host (`rtd6_present()` returns its address; abi.rs `PB_*`
/// and the SDK's `PresentBlock`): byte offsets, little endian, only u32 and f64 so it is the same
/// on wasm32 and natively. The host writes the frame, the published buffer and the inbox before
/// `on_frame`; the module appends to its outbox and command array, sets the camera, eye and
/// uniform slots and marks shader texels dirty, and the host reads and zeroes those after it. The
/// module registers its buffers (`*_PTR`, `*_CAP`) once, in `rtd6_present()`.
pub mod blk {
    /// 9 f64: dt, time, yaw, pitch, slot, published tick, steps per second, screen width, height.
    pub const NUMS: usize = 0;
    /// Two u64: the keys held (bit = mod key code), low then high.
    pub const KEYS: usize = 72;
    /// The sim's published buffer: its length (u32::MAX none; past `PUBLISHED_CAP` it was not written).
    pub const PUBLISHED_LEN: usize = 88;
    /// The inbox: bytes and messages the host wrote this frame (u32 length + bytes each).
    pub const INBOX_LEN: usize = 92;
    pub const INBOX_COUNT: usize = 96;
    /// Messages of the last frame that did not fit the batch (`send`'s FULL).
    pub const DROPPED: usize = 100;
    pub const PUBLISHED_PTR: usize = 104;
    pub const PUBLISHED_CAP: usize = 108;
    pub const INBOX_PTR: usize = 112;
    pub const INBOX_CAP: usize = 116;
    pub const OUTBOX_PTR: usize = 120;
    pub const OUTBOX_CAP: usize = 124;
    pub const CMD_PTR: usize = 128;
    pub const CMD_CAP: usize = 132;
    /// The module's: bytes and messages in the outbox (u32 length + bytes each) and bytes of commands.
    pub const OUTBOX_LEN: usize = 136;
    pub const OUTBOX_COUNT: usize = 140;
    pub const CMD_LEN: usize = 144;
    /// FLAG_*: which slots are set this frame.
    pub const FLAGS: usize = 148;
    /// The camera slot: 6 f64 (x, y, z, yaw, pitch, fov; NaN yaw / pitch keep the current); the eye slot: 3 f64.
    pub const CAMERA: usize = 152;
    pub const EYE: usize = 200;
    /// Data texture `i` (manifest order): the address of its texels (4 bytes each, in the module's memory),
    /// the dirty texel range `[lo, hi)`.
    pub const TEX_PTR: usize = 224;
    pub const TEX_LO: usize = 240;
    pub const TEX_HI: usize = 256;
    /// Uniform `k` is set this frame (bit k); its value is 4 f32 at `UNIFORMS + 16 k`.
    pub const UNIFORM_MASK: usize = 272;
    /// Counts frames: a module reading its inbox lazily can tell a new frame.
    pub const FRAME_NO: usize = 276;
    pub const UNIFORMS: usize = 280;
    pub const BYTES: usize = 408;
    pub const FLAG_CAMERA: u32 = 1;
    pub const FLAG_LOOK: u32 = 2;
    pub const FLAG_EYE: u32 = 4;
    /// Commands: records `[op u8, 0, payload length u16][payload]`.
    /// TEXT: x f32, y f32, rgb u32, size f32, then the UTF-8 text. SHOW: ref i64, then a look (`mod_wire::spec`).
    /// HIDE: ref i64. FLOAT: ref i64, rgb u32, then the text. CAMERA_RESET: none. POINTER_LOCK: on u8.
    pub const CMD_TEXT: u8 = 1;
    pub const CMD_SHOW: u8 = 2;
    pub const CMD_HIDE: u8 = 3;
    pub const CMD_FLOAT: u8 = 4;
    pub const CMD_CAMERA_RESET: u8 = 5;
    pub const CMD_POINTER_LOCK: u8 = 6;
    /// SPAWN_EFFECT: x f32, z f32, scale f32, then the effect name. REMOVE_PROP: the id.
    /// PROP: pos 3 x f32, rot f32, scale f32, visible u32, id length u16, asset length u16, anim length u16, 2 bytes 0, then id, asset, anim.
    pub const CMD_SPAWN_EFFECT: u8 = 7;
    pub const CMD_PROP: u8 = 8;
    pub const CMD_REMOVE_PROP: u8 = 9;
    /// Most bytes of outbox or commands a frame.
    pub const BUFFER_MAX: usize = 64 * 1024;
    #[cfg_attr(not(test), allow(dead_code))] // read by tests and the SDK / docs generators
    /// (name, offset) for the abi.rs check (`abi_header_matches_host_imports`).
    pub const OFFSETS: [(&str, usize); 26] = [("NUMS", NUMS), ("KEYS", KEYS), ("PUBLISHED_LEN", PUBLISHED_LEN), ("INBOX_LEN", INBOX_LEN), ("INBOX_COUNT", INBOX_COUNT),
        ("DROPPED", DROPPED), ("PUBLISHED_PTR", PUBLISHED_PTR), ("PUBLISHED_CAP", PUBLISHED_CAP), ("INBOX_PTR", INBOX_PTR), ("INBOX_CAP", INBOX_CAP),
        ("OUTBOX_PTR", OUTBOX_PTR), ("OUTBOX_CAP", OUTBOX_CAP), ("CMD_PTR", CMD_PTR), ("CMD_CAP", CMD_CAP), ("OUTBOX_LEN", OUTBOX_LEN),
        ("OUTBOX_COUNT", OUTBOX_COUNT), ("CMD_LEN", CMD_LEN), ("FLAGS", FLAGS), ("CAMERA", CAMERA), ("EYE", EYE), ("TEX_PTR", TEX_PTR),
        ("TEX_LO", TEX_LO), ("TEX_HI", TEX_HI), ("UNIFORM_MASK", UNIFORM_MASK), ("FRAME_NO", FRAME_NO), ("UNIFORMS", UNIFORMS)];
}

struct Host {
    limits: StoreLimits,
    /// The mod (`<mod id>`) whose shader data it may write.
    owner: String,
    /// The frame being run, for the reads (`entity_get`, `shader_id`...).
    frame: Option<Frame>,
    /// The entity calls' bookkeeping (`mod_refs::Api`): fuel and the looks it queued.
    call: std::cell::RefCell<crate::mod_refs::Call>,
}

/// One loaded presentation module.
pub struct Module {
    store: Store<Host>, on_frame: TypedFunc<f64, ()>, memory: wasmi::Memory,
    /// Where its block is (`rtd6_present()`).
    block: usize,
    /// Where its panic message header is (`rtd6_panic`), if it has one.
    panic_at: Option<usize>,
    /// The published buffer last copied in (it is copied again only when it changes).
    last_published: Option<Arc<[u8]>>,
    /// The sim module's `to_present` messages not delivered yet, oldest first.
    inbox: std::collections::VecDeque<Vec<u8>>,
    dropped: u32, frames: u32,
}

/// Fuel a host call costs beyond wasmi's: its measured time (one fuel is about 0.25 ns).
const CALL_FUEL: u64 = 36;
const NAME_FUEL: u64 = 200;

/// Runs an entity read (or look) against the frame's game, then charges the guest the host work.
fn entity<R>(c: &mut Caller<'_, Host>, gone: R, f: impl FnOnce(&crate::mod_refs::Api) -> R) -> Result<R, wasmi::Error> {
    let game = c.data().frame.as_ref().and_then(|f| f.game);
    let (out, fuel) = match game {
        Some(p) => { let api = crate::mod_refs::Api { g: p.game(), call: &c.data().call }; let out = f(&api); (out, api.take_fuel()) }
        None => (gone, 0),
    };
    let left = c.get_fuel()?.checked_sub(fuel + CALL_FUEL).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
    c.set_fuel(left)?;
    Ok(out)
}
fn memory_of(c: &Caller<'_, Host>) -> Option<wasmi::Memory> { c.get_export("memory")?.into_memory() }
fn read(c: &Caller<'_, Host>, ptr: u32, len: u32, max: usize) -> Option<Vec<u8>> {
    if len as usize > max { return None; }
    memory_of(c)?.data(c).get(ptr as usize..(ptr as usize).checked_add(len as usize)?).map(<[u8]>::to_vec)
}
fn write(c: &mut Caller<'_, Host>, ptr: u32, bytes: &[u8]) -> Result<(), wasmi::Error> {
    let m = memory_of(c).ok_or_else(|| wasmi::Error::new("no memory"))?;
    m.write(c, ptr as usize, bytes).map_err(|_| wasmi::Error::new("bad pointer"))
}
/// The shader declarations, staging copies and owning mod, if this frame has them.
fn shaders(c: &Caller<'_, Host>) -> Option<(Arc<Vec<crate::mod_shaders::Decl>>, crate::mod_shaders::Shared, String)> {
    let h = c.data();
    h.frame.as_ref()?.shaders.as_ref().map(|(d, s)| (d.clone(), s.clone(), h.owner.clone()))
}
fn u32_at(d: &[u8], at: usize) -> u32 { u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) }
fn f64_at(d: &[u8], at: usize) -> f64 { f64::from_le_bytes(d[at..at + 8].try_into().unwrap_or([0; 8])) }
fn f32_at(d: &[u8], at: usize) -> f32 { f32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) }
/// `ptr..ptr + len` if it is inside `size` bytes.
fn span(size: usize, ptr: u32, len: usize) -> Option<std::ops::Range<usize>> { let a = ptr as usize; let b = a.checked_add(len)?; (b <= size).then_some(a..b) }

impl Module {
    /// Loads a presentation module of mod `owner`. Refused: an import outside `IMPORTS` (named in
    /// the error), no `on_frame(f64)`, no `rtd6_present() -> u32` (the block) or `memory`, a block
    /// outside its memory, too large, or a start function past `START_FUEL`.
    pub fn new(wasm: &[u8], owner: &str) -> Result<Self, String> {
        if wasm.len() > MAX_BYTES { return Err("Presentation module is too large".into()); }
        crate::mod_wasm::check_cost(wasm)?;
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = WasmModule::new(&engine, wasm).map_err(|e| e.to_string())?;
        for i in module.imports() {
            if i.module() != IMPORT_MODULE || !IMPORTS.contains(&i.name()) || !matches!(i.ty(), ExternType::Func(_)) {
                return Err(format!("Presentation module imports {}.{}: it may import only {IMPORT_MODULE}.{{{}}}", i.module(), i.name(), IMPORTS.join(", ")));
            }
        }
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY_BYTES).table_elements(4096).instances(1).memories(1).tables(1).build();
        let mut store = Store::new(&engine, Host { limits, owner: owner.to_owned(), frame: None, call: std::cell::RefCell::new(crate::mod_refs::Call::new(owner.into(), 2)) });
        store.limiter(|h| &mut h.limits);
        store.set_fuel(START_FUEL).map_err(|e| e.to_string())?;
        let mut linker = <Linker<Host>>::new(&engine);
        let e = |e: wasmi::errors::LinkerError| e.to_string();
        // The mod's shader data (`mod_shaders`; u32::MAX / 2 refused): only this module writes it
        // (the sim module has no shader calls), so the sim never waits on, or lags behind, a texture.
        // `shader_id` is for a module's setup (data texture `i` is slot `i` of the block's texture table);
        // texels and uniforms go through the block.
        linker.func_wrap("rtd6_present", "shader_id", |mut c: Caller<'_, Host>, p: u32, n: u32| -> Result<u32, wasmi::Error> {
            let left = c.get_fuel()?.checked_sub(NAME_FUEL).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
            c.set_fuel(left)?;
            let (Some(name), Some((decls, _, owner))) = (read(&c, p, n, 64).and_then(|b| String::from_utf8(b).ok()), shaders(&c)) else { return Ok(u32::MAX) };
            Ok(crate::mod_shaders::id_of(&decls, &owner, &name))
        }).map_err(e)?;
        // Reads (as the sim module's calls of the same names; nothing here changes the game):
        linker.func_wrap("rtd6_present", "field", |c: Caller<'_, Host>, p: u32, n: u32| -> u32 {
            read(&c, p, n, 64).and_then(|b| String::from_utf8(b).ok()).and_then(|name| crate::mod_runtime::field_id(&name)).unwrap_or(u32::MAX)
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "entity_get", |mut c: Caller<'_, Host>, r: i64, field: u32| -> Result<f64, wasmi::Error> {
            let v = entity(&mut c, None, |a| a.get(r, field))?.unwrap_or(f64::NAN);
            Ok(if v.is_nan() { f64::NAN } else { v })
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "status_get", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32, what: u32| -> Result<f64, wasmi::Error> {
            let Some(id) = read(&c, p, n, 64).and_then(|b| String::from_utf8(b).ok()) else { return Ok(f64::NAN) };
            let got = entity(&mut c, None, |a| a.status(r, &id))?;
            Ok(got.map_or(f64::NAN, |(stacks, secs, source)| match what { 0 => stacks as f64, 1 => secs, 2 => source as f64, _ => f64::NAN }))
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "query", |mut c: Caller<'_, Host>, p: u32, n: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
            let Some(spec) = read(&c, p, n, QUERY_BYTES).and_then(|b| crate::mod_wire::spec(&b).ok()).and_then(crate::mod_refs::QuerySpec::of) else { return Ok(-1) };
            let Some(refs) = entity(&mut c, None, |a| a.query_spec(&spec))? else { return Ok(-1) };
            let fit: Vec<u8> = refs.iter().take(cap as usize).flat_map(|r| r.to_le_bytes()).collect();
            write(&mut c, out, &fit)?;
            Ok(refs.len() as i32)
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "query_rows", |mut c: Caller<'_, Host>, p: u32, n: u32, fp: u32, fnum: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
            let Some(spec) = read(&c, p, n, QUERY_BYTES).and_then(|b| crate::mod_wire::spec(&b).ok()).and_then(crate::mod_refs::QuerySpec::of) else { return Ok(-1) };
            let Some(fb) = read(&c, fp, fnum.min(17).saturating_mul(4), 68) else { return Err(wasmi::Error::new("bad pointer")) };
            let fields: Vec<u32> = fb.chunks_exact(4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect();
            let Some((rows, data)) = entity(&mut c, None, |a| a.query_rows(&spec, &fields, cap as usize))? else { return Ok(-1) };
            write(&mut c, out, &data)?;
            Ok(rows as i32)
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "helper", |mut c: Caller<'_, Host>, id: u32, ap: u32, n: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
            if n > 8 || id > u16::MAX as u32 { return Ok(-1); }
            let Some(ab) = read(&c, ap, n * 8, 64) else { return Err(wasmi::Error::new("bad pointer")) };
            let args: Vec<f64> = ab.chunks_exact(8).map(|x| f64::from_le_bytes(x.try_into().unwrap())).collect();
            let mut o = [0.0; crate::mod_helpers::MAX_OUT];
            let Some(k) = entity(&mut c, None, |a| a.helper(id as u16, &args, &mut o))? else { return Ok(-1) };
            let fit: Vec<u8> = o[..k.min(cap as usize)].iter().flat_map(|v| v.to_le_bytes()).collect();
            write(&mut c, out, &fit)?;
            Ok(k as i32)
        }).map_err(e)?;
        // A line for the mod's author (`mod_log`); nothing reads it back.
        linker.func_wrap("rtd6_present", "log", |mut c: Caller<'_, Host>, p: u32, n: u32| -> Result<u32, wasmi::Error> {
            if n as usize > crate::mod_log::LOG_BYTES { return Ok(crate::mod_refs::INVALID); }
            let Some(b) = read(&c, p, n, crate::mod_log::LOG_BYTES) else { return Err(wasmi::Error::new("bad pointer")) };
            let left = c.get_fuel()?.checked_sub(NAME_FUEL + b.len() as u64).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
            c.set_fuel(left)?;
            crate::mod_log::line(&c.data().owner, &String::from_utf8_lossy(&b));
            Ok(0)
        }).map_err(e)?;
        let instance = linker.instantiate_and_start(&mut store, &module).map_err(|e| e.to_string())?;
        let on_frame = instance.get_typed_func::<f64, ()>(&store, "on_frame").map_err(|_| "Presentation module has no on_frame(f64) export".to_owned())?;
        let memory = instance.get_memory(&store, "memory").ok_or("Presentation module has no memory export")?;
        let block_of = instance.get_typed_func::<(), u32>(&store, "rtd6_present")
            .map_err(|_| "Presentation module has no rtd6_present() -> u32 export (its block: build it with rtd6_mod)".to_owned())?;
        let block = block_of.call(&mut store, ()).map_err(|e| e.to_string())? as usize;
        if !block.is_multiple_of(8) || block.checked_add(blk::BYTES).is_none_or(|end| end > memory.data_size(&store)) {
            return Err("Presentation module's block (rtd6_present) is not 8-aligned inside its memory".into());
        }
        let panic_at = crate::mod_wasm::panic_header(&instance, &mut store);
        Ok(Self { store, on_frame, memory, block, panic_at, last_published: None, inbox: Default::default(), dropped: 0, frames: 0 })
    }
    /// Tests: the guest's memory.
    #[cfg(test)] fn memory(&self) -> Vec<u8> { self.memory.data(&self.store).to_vec() }
    /// The sim module's messages made since the last frame (in order; at most `INBOX` kept). They reach the
    /// module's inbox array on the next frame, as many as fit.
    pub fn deliver(&mut self, messages: impl IntoIterator<Item = Vec<u8>>) {
        self.inbox.extend(messages);
        while self.inbox.len() > INBOX { self.inbox.pop_front(); }
    }
    /// Fills the block before `on_frame`: the frame, the published buffer (when it changed), the inbox.
    fn write_block(&mut self, frame: &Frame) -> Result<(), String> {
        let b = self.block;
        let data = self.memory.data_mut(&mut self.store);
        if b + blk::BYTES > data.len() { return Err("Presentation module's block is outside its memory".into()); }
        for (k, v) in frame.nums.iter().enumerate() { data[b + blk::NUMS + k * 8..b + blk::NUMS + k * 8 + 8].copy_from_slice(&v.to_le_bytes()); }
        data[b + blk::KEYS..b + blk::KEYS + 8].copy_from_slice(&(frame.keys as u64).to_le_bytes());
        data[b + blk::KEYS + 8..b + blk::KEYS + 16].copy_from_slice(&((frame.keys >> 64) as u64).to_le_bytes());
        self.frames = self.frames.wrapping_add(1);
        let put = |data: &mut [u8], off: usize, v: u32| data[b + off..b + off + 4].copy_from_slice(&v.to_le_bytes());
        put(data, blk::FRAME_NO, self.frames);
        put(data, blk::DROPPED, self.dropped);
        // The published buffer: copied only when it is a new one (and fits what the module reserved).
        let changed = match (&self.last_published, &frame.published) { (Some(a), Some(c)) => !Arc::ptr_eq(a, c), (None, None) => false, _ => true };
        put(data, blk::PUBLISHED_LEN, frame.published.as_ref().map_or(u32::MAX, |p| p.len() as u32));
        if let (true, Some(p)) = (changed, &frame.published) {
            let (ptr, cap) = (u32_at(data, b + blk::PUBLISHED_PTR), u32_at(data, b + blk::PUBLISHED_CAP) as usize);
            if p.len() <= cap && let Some(r) = span(data.len(), ptr, p.len()) { data[r].copy_from_slice(p); }
        }
        self.last_published.clone_from(&frame.published);
        // The inbox: the messages that fit, length-prefixed; the rest wait for the next frame.
        let (ptr, cap) = (u32_at(data, b + blk::INBOX_PTR) as usize, u32_at(data, b + blk::INBOX_CAP) as usize);
        let (mut at, mut count) = (0usize, 0u32);
        while let Some(m) = self.inbox.front() {
            let end = at + 4 + m.len();
            if end > cap || ptr + end > data.len() { break; }
            data[ptr + at..ptr + at + 4].copy_from_slice(&(m.len() as u32).to_le_bytes());
            data[ptr + at + 4..ptr + end].copy_from_slice(m);
            (at, count) = (end, count + 1);
            self.inbox.pop_front();
        }
        put(data, blk::INBOX_LEN, at as u32);
        put(data, blk::INBOX_COUNT, count);
        Ok(())
    }
    /// Reads what `on_frame` put in the block (every pointer, length and count checked: it is the module's
    /// memory, so anything may be there) as a `FrameOut`, and the fuel the host work cost. A malformed
    /// block is an error: the module is disabled like a trap.
    fn read_block(&self, room: usize, frame: &Frame) -> Result<(FrameOut, u64), String> {
        let data = self.memory.data(&self.store);
        let b = self.block;
        let blk_ = data.get(b..b + blk::BYTES).ok_or("Presentation module's block is outside its memory")?;
        let u = |off: usize| u32_at(blk_, off);
        let mut out = FrameOut::default();
        let mut work = 0u64;
        // Messages for the sim module.
        let (ptr, cap, len, count) = (u(blk::OUTBOX_PTR), u(blk::OUTBOX_CAP) as usize, u(blk::OUTBOX_LEN) as usize, u(blk::OUTBOX_COUNT) as usize);
        if len > cap || len > blk::BUFFER_MAX || count > len / 4 { return Err("Presentation module's outbox is longer than its buffer".into()); }
        if len > 0 {
            let buf = &data[span(data.len(), ptr, len).ok_or("Presentation module's outbox is outside its memory")?];
            let mut at = 0;
            for _ in 0..count {
                if at + 4 > len { return Err("Presentation module's outbox ends inside a message".into()); }
                let n = u32_at(buf, at) as usize;
                at += 4;
                if at + n > len { return Err("Presentation module's outbox ends inside a message".into()); }
                let m = &buf[at..at + n];
                at += n;
                if n > ModMessage::MAX_BYTES { continue; }
                if out.sent.len() >= room { out.dropped += 1; continue; }
                out.sent.push(m.to_vec());
            }
            work += len as u64 / 8;
        }
        // Commands: screen text, looks, floating text, camera reset, pointer lock.
        let (ptr, cap, len) = (u(blk::CMD_PTR), u(blk::CMD_CAP) as usize, u(blk::CMD_LEN) as usize);
        if len > cap || len > blk::BUFFER_MAX { return Err("Presentation module's command array is longer than its buffer".into()); }
        if len > 0 {
            let buf = &data[span(data.len(), ptr, len).ok_or("Presentation module's command array is outside its memory")?];
            let host = self.store.data();
            let api = frame.game.as_ref().map(|p| crate::mod_refs::Api { g: p.game(), call: &host.call });
            let mut at = 0;
            while at < len {
                if at + 4 > len { return Err("Presentation module's command array ends inside a command".into()); }
                let (op, n) = (buf[at], u16::from_le_bytes([buf[at + 2], buf[at + 3]]) as usize);
                at += 4;
                if at + n > len { return Err("Presentation module's command array ends inside a command".into()); }
                let p = &buf[at..at + n];
                at += n;
                let rgb = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
                match op {
                    blk::CMD_TEXT if n >= 16 => {
                        let (x, y, size) = (f32_at(p, 0), f32_at(p, 4), f32_at(p, 12));
                        let Ok(text) = std::str::from_utf8(&p[16..]) else { continue };
                        if ![x, y, size].iter().all(|v| v.is_finite()) || !(4.0..=200.0).contains(&size) || text.len() > TEXT_BYTES || text.chars().any(char::is_control) || out.texts.len() >= MAX_TEXTS { continue; }
                        out.texts.push(Text { at: [x, y], text: text.to_owned(), rgb: rgb(u32_at(p, 8)), size });
                    }
                    blk::CMD_SHOW if n >= 8 && n - 8 <= QUERY_BYTES => {
                        if let (Some(api), Ok(spec)) = (&api, crate::mod_wire::spec(&p[8..])) { api.show(f64_ref(p), spec); }
                    }
                    blk::CMD_HIDE if n >= 8 => { if let Some(api) = &api { api.hide(f64_ref(p)); } }
                    blk::CMD_FLOAT if n >= 12 => {
                        if let (Some(api), Ok(text)) = (&api, std::str::from_utf8(&p[12..])) && text.len() <= TEXT_BYTES { api.float_text(f64_ref(p), text, rgb(u32_at(p, 8))); }
                    }
                    blk::CMD_SPAWN_EFFECT if n >= 12 => {
                        let (pos, scale) = ([f32_at(p, 0), f32_at(p, 4)], f32_at(p, 8));
                        let Ok(fx) = std::str::from_utf8(&p[12..]) else { continue };
                        if crate::mod_runtime::valid_effect(&pos, fx, scale) && out.effects.len() < MAX_EFFECTS { out.effects.push((pos, fx.to_owned(), scale)); }
                    }
                    blk::CMD_PROP if n >= 32 => {
                        let (il, al, nl) = (u16::from_le_bytes([p[24], p[25]]) as usize, u16::from_le_bytes([p[26], p[27]]) as usize, u16::from_le_bytes([p[28], p[29]]) as usize);
                        if 32 + il + al + nl != n { continue; }
                        let text = |a: usize, l: usize| std::str::from_utf8(&p[a..a + l]).ok();
                        let (Some(id), Some(asset), Some(anim)) = (text(32, il), text(32 + il, al), text(32 + il + al, nl)) else { continue };
                        let pos = [f32_at(p, 0), f32_at(p, 4), f32_at(p, 8)];
                        let (rot, scale) = (f32_at(p, 12), f32_at(p, 16));
                        if crate::mod_runtime::valid_prop(id, asset, &pos, rot, scale, anim) && out.props.len() < MAX_PROP_OPS {
                            out.props.push(PropOp::Set(crate::mod_runtime::ModProp { owner: self.store.data().owner.clone(), id: id.to_owned(), asset: asset.to_owned(), pos, rot, scale, anim: anim.to_owned(), visible: u32_at(p, 20) != 0 }));
                        }
                    }
                    blk::CMD_REMOVE_PROP => {
                        if let Ok(id) = std::str::from_utf8(p) && crate::mod_runtime::valid_prop_id(id, false) && out.props.len() < MAX_PROP_OPS { out.props.push(PropOp::Remove(id.to_owned())); }
                    }
                    blk::CMD_CAMERA_RESET => { if out.camera.len() < MAX_CAMERA_CALLS { out.camera.push(CameraCall::Reset); } }
                    blk::CMD_POINTER_LOCK if n >= 1 => { if out.camera.len() < MAX_CAMERA_CALLS { out.camera.push(CameraCall::Lock(p[0] != 0)); } }
                    _ => return Err(format!("Presentation module wrote command {op} ({n} bytes) that this game does not know")),
                }
            }
            if let Some(api) = &api { work += api.take_fuel(); }
            work += len as u64 / 8;
        }
        // The camera slot and the eye (latest wins).
        let flags = u(blk::FLAGS);
        if flags & blk::FLAG_CAMERA != 0 {
            use crate::mod_camera as cam;
            let f = |i: usize| f64_at(blk_, blk::CAMERA + i * 8);
            let (x, y, z, yaw, pitch, fov) = (f(0), f(1), f(2), f(3), f(4), f(5));
            let opt = |v: f64| (!v.is_nan()).then_some(v as f32);
            let r = cam::Request { eye: [x as f32, y as f32, z as f32], yaw: opt(yaw), pitch: opt(pitch), fov: fov as f32, near: cam::NEAR, far: cam::FAR,
                player: Some(frame.nums[FRAME_SLOT] as u8), blend_ticks: 0, mode: if flags & blk::FLAG_LOOK != 0 { cam::Mode::Look } else { cam::Mode::Fixed },
                sensitivity: cam::SENSITIVITY, pitch_min: -cam::PITCH_LIMIT, pitch_max: cam::PITCH_LIMIT };
            if [x, y, z, fov].iter().all(|v| v.is_finite()) && r.valid() { out.camera.push(CameraCall::Set(r)); }
        }
        if flags & blk::FLAG_EYE != 0 {
            let e = [f64_at(blk_, blk::EYE), f64_at(blk_, blk::EYE + 8), f64_at(blk_, blk::EYE + 16)];
            if e.iter().all(|v| v.is_finite()) { out.eye = Some(e); }
        }
        // Shader data: the dirty texel ranges and the set uniforms, under one lock.
        if let Some((decls, shared)) = &frame.shaders {
            let owner = &self.store.data().owner;
            let mut textures = Vec::new();
            for i in 0..crate::mod_shaders::MAX_DATA {
                let (ptr, lo, hi) = (u(blk::TEX_PTR + i * 4), u(blk::TEX_LO + i * 4) as usize, u(blk::TEX_HI + i * 4) as usize);
                if lo >= hi || ptr == 0 { continue; }
                let Some(texels) = crate::mod_shaders::texel_count(decls, owner, i) else { continue };
                if hi > texels as usize { continue; }
                let Some(r) = span(data.len(), ptr.wrapping_add(lo as u32 * 4), (hi - lo) * 4).filter(|_| (ptr as usize) <= u32::MAX as usize - hi * 4) else { continue };
                work += (hi - lo) as u64 / 2;
                textures.push((i, lo as u32, &data[r]));
            }
            let mask = u(blk::UNIFORM_MASK);
            let uniforms: Vec<(usize, [f32; 4])> = (0..crate::mod_shaders::MAX_UNIFORMS).filter(|k| mask >> k & 1 != 0)
                .map(|k| (k, std::array::from_fn(|c| f32_at(blk_, blk::UNIFORMS + k * 16 + c * 4)))).collect();
            if !textures.is_empty() || !uniforms.is_empty() { crate::mod_shaders::apply_block(decls, shared, owner, &textures, &uniforms); }
        }
        Ok((out, work))
    }
    /// Zeroes what the host just took (the module appends to the same block again next frame).
    fn clear_block(&mut self) {
        let b = self.block;
        let data = self.memory.data_mut(&mut self.store);
        if let Some(d) = data.get_mut(b + blk::OUTBOX_LEN..b + blk::FLAGS + 4) { d.fill(0); }
        if let Some(d) = data.get_mut(b + blk::TEX_LO..b + blk::TEX_HI + 16) { d.fill(0); }
        if let Some(d) = data.get_mut(b + blk::UNIFORM_MASK..b + blk::UNIFORM_MASK + 4) { d.fill(0); }
    }
    /// Runs `on_frame(dt)` with `frame` and at most `fuel`, `room` messages left in the batch.
    /// What it asked for, and the fuel it used (the host's work on its block included).
    pub fn frame(&mut self, frame: Frame, room: usize, fuel: u64) -> (Result<FrameOut, String>, u64) {
        if let Err(e) = self.store.set_fuel(fuel) { return (Err(e.to_string()), 0); }
        if let Err(e) = self.write_block(&frame) { return (Err(e), 0); }
        let dt = frame.nums[FRAME_DT];
        let h = self.store.data_mut();
        h.frame = Some(frame);
        *h.call.borrow_mut() = crate::mod_refs::Call::new(h.owner.as_str().into(), 2);
        let run = self.on_frame.call(&mut self.store, dt);
        let mut used = fuel - self.store.get_fuel().unwrap_or(0);
        let frame = self.store.data_mut().frame.take().unwrap_or_default();
        if let Err(e) = run {
            let said = self.panic_at.and_then(|at| crate::mod_wasm::take_panic(self.memory.data_mut(&mut self.store), at));
            return (Err(crate::mod_wasm::explain(&e, fuel, said)), used);
        }
        let read = self.read_block(room, &frame);
        self.clear_block();
        match read {
            Err(e) => (Err(e), used),
            Ok((mut out, work)) => {
                used += work;
                out.visuals = std::mem::take(&mut self.store.data().call.borrow_mut().visuals);
                self.dropped = out.dropped;
                (Ok(out), used)
            }
        }
    }
}
/// The entity reference at the start of a command's payload.
fn f64_ref(p: &[u8]) -> i64 { i64::from_le_bytes(p[..8].try_into().unwrap_or([0; 8])) }

// ---- Rhai presentation modules --------------------------------------------------------------
// A script's presentation module may be Rhai source instead of Wasm: the same `on_frame(dt)`, the
// same reads and the same effects (screen text, camera, shader data, looks, messages), as Rhai
// functions of a separate engine, so the sim module's Rhai calls are not in it. About 8-10x
// slower than Wasm (`rhai_presentation_cost`), still a fraction of a percent of a frame; its
// budget is `RHAI_OPS` operations a frame. `this` keeps its state between frames.

/// Operations one `on_frame` may run, host work (entity reads) charged like the sim engine's.
pub const RHAI_OPS: u64 = 5_000;
/// Largest source.
pub const RHAI_MAX_BYTES: usize = 32 * 1024;

struct RState { frame: Frame, out: FrameOut, room: usize, shader_bytes: usize, inbox: std::collections::VecDeque<Vec<u8>>, owner: String }
thread_local! {
    /// The running Rhai `on_frame`'s state (set by `RhaiModule::frame` for the call only).
    static RS: std::cell::RefCell<Option<RState>> = const { std::cell::RefCell::new(None) };
}
fn with_state<R>(default: R, f: impl FnOnce(&mut RState) -> R) -> R { RS.with(|s| s.borrow_mut().as_mut().map_or(default, f)) }
fn num(v: &rhai::Dynamic) -> f64 { v.as_float().ok().or_else(|| v.as_int().ok().map(|i| i as f64)).unwrap_or(f64::NAN) }
type ShaderParts = (Arc<Vec<crate::mod_shaders::Decl>>, crate::mod_shaders::Shared, String, u32);
fn shader_parts(name: &str) -> Option<ShaderParts> {
    with_state(None, |s| s.frame.shaders.as_ref().map(|(d, sh)| (d.clone(), sh.clone(), s.owner.clone())))
        .map(|(d, sh, o)| { let id = crate::mod_shaders::id_of(&d, &o, name); (d, sh, o, id) })
}
/// Writes `bytes` at texel `first` of data texture `name` and marks those texels for upload.
fn shader_put(name: &str, first: i64, bytes: &[u8]) -> i64 {
    let refused = crate::mod_shaders::REFUSED as i64;
    let (Some((decls, shared, owner, id)), Ok(first)) = (shader_parts(name), u32::try_from(first)) else { return refused };
    let Some(offset) = first.checked_mul(4) else { return refused };
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) { return refused; }
    let mut used = with_state(0, |s| s.shader_bytes);
    let r = crate::mod_shaders::write(&decls, &shared, &owner, id, offset, bytes, &mut used);
    with_state((), |s| s.shader_bytes = used);
    if r != 0 { return r as i64; }
    crate::mod_shaders::dirty(&decls, &shared, &owner, id, first, (bytes.len() / 4) as u32) as i64
}
fn rhai_engine(ops: Arc<std::sync::atomic::AtomicU64>) -> rhai::Engine {
    use rhai::Dynamic;
    let mut e = rhai::Engine::new();
    e.set_module_resolver(rhai::module_resolvers::StaticModuleResolver::new());
    e.set_max_call_levels(16).set_max_expr_depths(32, 32).set_max_string_size(8192).set_max_array_size(8192).set_max_map_size(8192);
    e.disable_symbol("eval");
    // `print` / `debug`: lines for the mod's author (`mod_log`).
    e.on_print(|t| with_state((), |s| crate::mod_log::line(&s.owner, t)));
    e.on_debug(|t, _, _| with_state((), |s| crate::mod_log::line(&s.owner, t)));
    e.on_progress(move |_| (ops.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= RHAI_OPS).then(|| Dynamic::from("Presentation frame budget exceeded")));
    // Reads and looks as the sim engine has them (`get`, `status`, `query`, `show`, `hide`, `float_text`, refs, helpers):
    crate::mod_runtime::entity_reads(&mut e);
    crate::mod_runtime::scoped_helpers(&mut e);
    // This frame, as `frame(FRAME_*)`, `key_held(code)`:
    e.register_fn("frame", |field: i64| -> f64 { with_state(f64::NAN, |s| usize::try_from(field).ok().and_then(|k| s.frame.nums.get(k).copied()).unwrap_or(f64::NAN)) });
    e.register_fn("key_held", |code: i64| -> bool { with_state(false, |s| (0..128).contains(&code) && s.frame.keys >> code & 1 != 0) });
    // The sim module's last `publish` (a blob; () if none) and the next `to_present` message (taken off; () if none):
    e.register_fn("published", || -> Dynamic { with_state(Dynamic::UNIT, |s| s.frame.published.as_ref().map_or(Dynamic::UNIT, |b| Dynamic::from_blob(b.to_vec()))) });
    e.register_fn("recv", || -> Dynamic { with_state(Dynamic::UNIT, |s| s.inbox.pop_front().map_or(Dynamic::UNIT, Dynamic::from_blob)) });
    // Bytes for the sim module's `on_message`, with this player's next input batch: 0, 2 too long, 3 batch full.
    e.register_fn("send", |b: rhai::Blob| -> i64 {
        with_state(INVALID as i64, |s| {
            if b.len() > ModMessage::MAX_BYTES { return INVALID as i64; }
            if s.room == 0 { s.out.dropped += 1; return FULL as i64; }
            s.room -= 1;
            s.out.sent.push(b.to_vec());
            OK as i64
        })
    });
    e.register_fn("eye", |x: Dynamic, y: Dynamic, z: Dynamic| -> i64 {
        let v = [num(&x), num(&y), num(&z)];
        if !v.iter().all(|v| v.is_finite()) { return INVALID as i64; }
        with_state(INVALID as i64, |s| { s.out.eye = Some(v); OK as i64 })
    });
    e.register_fn("overlay_text", |x: Dynamic, y: Dynamic, text: &str, rgb: i64, size: Dynamic| -> i64 {
        let (x, y, size) = (num(&x), num(&y), num(&size));
        if ![x, y, size].iter().all(|v| v.is_finite()) || !(4.0..=200.0).contains(&size) || text.len() > TEXT_BYTES || text.chars().any(char::is_control) { return INVALID as i64; }
        with_state(INVALID as i64, |s| {
            if s.out.texts.len() >= MAX_TEXTS { return FULL as i64; }
            s.out.texts.push(Text { at: [x as f32, y as f32], text: text.to_owned(), rgb: [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8], size: size as f32 });
            OK as i64
        })
    });
    // Effects and props on this machine only: `spawn_effect(x, z, fx, scale)`, `prop(id, asset, x, y, z, rot, scale, anim, visible)`, `remove_prop(id)`;
    // 0 done, 2 refused, 3 too many this frame.
    e.register_fn("spawn_effect", |x: Dynamic, z: Dynamic, fx: &str, scale: Dynamic| -> i64 {
        let (pos, scale) = ([num(&x) as f32, num(&z) as f32], num(&scale) as f32);
        if !crate::mod_runtime::valid_effect(&pos, fx, scale) { return INVALID as i64; }
        with_state(INVALID as i64, |s| if s.out.effects.len() >= MAX_EFFECTS { FULL as i64 } else { s.out.effects.push((pos, fx.to_owned(), scale)); OK as i64 })
    });
    e.register_fn("prop", |id: &str, asset: &str, x: Dynamic, y: Dynamic, z: Dynamic, rot: Dynamic, scale: Dynamic, anim: &str, visible: bool| -> i64 {
        let (pos, rot, scale) = ([num(&x) as f32, num(&y) as f32, num(&z) as f32], num(&rot) as f32, num(&scale) as f32);
        if !crate::mod_runtime::valid_prop(id, asset, &pos, rot, scale, anim) { return INVALID as i64; }
        with_state(INVALID as i64, |s| {
            if s.out.props.len() >= MAX_PROP_OPS { return FULL as i64; }
            s.out.props.push(PropOp::Set(crate::mod_runtime::ModProp { owner: s.owner.clone(), id: id.to_owned(), asset: asset.to_owned(), pos, rot, scale, anim: anim.to_owned(), visible }));
            OK as i64
        })
    });
    e.register_fn("remove_prop", |id: &str| -> i64 {
        if !crate::mod_runtime::valid_prop_id(id, false) { return INVALID as i64; }
        with_state(INVALID as i64, |s| if s.out.props.len() >= MAX_PROP_OPS { FULL as i64 } else { s.out.props.push(PropOp::Remove(id.to_owned())); OK as i64 })
    });
    // This machine's camera, as `rtd6_present.camera` (yaw / pitch (): keep the current):
    e.register_fn("camera", |x: Dynamic, y: Dynamic, z: Dynamic, yaw: Dynamic, pitch: Dynamic, fov: Dynamic, look: bool| -> i64 {
        use crate::mod_camera as cam;
        let (x, y, z, yaw, pitch, fov) = (num(&x), num(&y), num(&z), num(&yaw), num(&pitch), num(&fov));
        with_state(INVALID as i64, |s| {
            let slot = s.frame.nums[FRAME_SLOT] as u8;
            let opt = |v: f64| (!v.is_nan()).then_some(v as f32);
            let r = cam::Request { eye: [x as f32, y as f32, z as f32], yaw: opt(yaw), pitch: opt(pitch), fov: fov as f32, near: cam::NEAR, far: cam::FAR,
                player: Some(slot), blend_ticks: 0, mode: if look { cam::Mode::Look } else { cam::Mode::Fixed },
                sensitivity: cam::SENSITIVITY, pitch_min: -cam::PITCH_LIMIT, pitch_max: cam::PITCH_LIMIT };
            if ![x, y, z, fov].iter().all(|v| v.is_finite()) || !r.valid() { return INVALID as i64; }
            if s.out.camera.len() >= MAX_CAMERA_CALLS { return FULL as i64; }
            s.out.camera.push(CameraCall::Set(r));
            OK as i64
        })
    });
    e.register_fn("camera_reset", || -> i64 { with_state(INVALID as i64, |s| if s.out.camera.len() >= MAX_CAMERA_CALLS { FULL as i64 } else { s.out.camera.push(CameraCall::Reset); OK as i64 }) });
    e.register_fn("pointer_lock", |on: bool| -> i64 { with_state(INVALID as i64, |s| if s.out.camera.len() >= MAX_CAMERA_CALLS { FULL as i64 } else { s.out.camera.push(CameraCall::Lock(on)); OK as i64 }) });
    // Shader data of this mod (`mod_shaders`), by declared name; 0 done, 2 refused. `shader_texel(name, index, r, g, b, a)`,
    // `shader_texels(name, first, blob)` (RGBA bytes), `shader_uniform(name, x, y, z, w)`.
    e.register_fn("shader_texel", |name: &str, index: i64, r: i64, g: i64, b: i64, a: i64| -> i64 { shader_put(name, index, &[r, g, b, a].map(|v| v.clamp(0, 255) as u8)) });
    e.register_fn("shader_texels", |name: &str, first: i64, b: rhai::Blob| -> i64 { shader_put(name, first, &b) });
    e.register_fn("shader_uniform", |name: &str, x: Dynamic, y: Dynamic, z: Dynamic, w: Dynamic| -> i64 {
        let Some((decls, shared, owner, id)) = shader_parts(name) else { return crate::mod_shaders::REFUSED as i64 };
        crate::mod_shaders::uniform(&decls, &shared, &owner, id, [num(&x) as f32, num(&y) as f32, num(&z) as f32, num(&w) as f32]) as i64
    });
    e
}

/// One loaded Rhai presentation module.
pub struct RhaiModule {
    engine: rhai::Engine, ast: rhai::AST, state: rhai::Dynamic, ops: Arc<std::sync::atomic::AtomicU64>,
    inbox: std::collections::VecDeque<Vec<u8>>, owner: String,
}
impl RhaiModule {
    /// Compiles a presentation module's Rhai source of mod `owner`. Refused: too large, a syntax error,
    /// no `on_frame(dt)`. Top-level statements are not run.
    pub fn new(source: &str, owner: &str) -> Result<Self, String> {
        if source.len() > RHAI_MAX_BYTES { return Err("Presentation module is too large".into()); }
        let ops = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let engine = rhai_engine(ops.clone());
        let ast = engine.compile(source).map_err(|e| e.to_string())?;
        if !ast.iter_functions().any(|f| f.name == "on_frame" && f.params.len() == 1) { return Err("Presentation module has no on_frame(dt) function".into()); }
        Ok(Self { engine, ast, state: rhai::Map::new().into(), ops, inbox: Default::default(), owner: owner.to_owned() })
    }
    pub fn deliver(&mut self, messages: impl IntoIterator<Item = Vec<u8>>) {
        self.inbox.extend(messages);
        while self.inbox.len() > INBOX { self.inbox.pop_front(); }
    }
    /// As `Module::frame`: what it asked for and the operations it used (the `fuel` argument is Wasm's, `RHAI_OPS` is the limit here).
    pub fn frame(&mut self, frame: Frame, room: usize, _fuel: u64) -> (Result<FrameOut, String>, u64) {
        self.ops.store(0, std::sync::atomic::Ordering::Relaxed);
        let dt = frame.nums[FRAME_DT];
        let game = frame.game;
        let call = crate::mod_runtime::CallCell::new({
            let mut c = crate::mod_refs::Call::new(self.owner.as_str().into(), 2);
            c.ops = Some(self.ops.clone());
            c
        });
        RS.with(|s| *s.borrow_mut() = Some(RState { frame, out: FrameOut::default(), room, shader_bytes: 0, inbox: std::mem::take(&mut self.inbox), owner: self.owner.clone() }));
        let run = {
            let _scope = game.as_ref().map(|p| crate::mod_runtime::GameScopeGuard::enter(p.game(), &call));
            let mut scope = rhai::Scope::new();
            self.engine.call_fn_with_options::<rhai::Dynamic>(
                rhai::CallFnOptions::new().eval_ast(false).rewind_scope(true).bind_this_ptr(&mut self.state), &mut scope, &self.ast, "on_frame", (dt,))
        };
        let st = RS.with(|s| s.borrow_mut().take());
        let used = self.ops.load(std::sync::atomic::Ordering::Relaxed);
        let Some(mut st) = st else { return (Err("no state".into()), used) };
        self.inbox = std::mem::take(&mut st.inbox);
        st.out.visuals = std::mem::take(&mut call.borrow_mut().visuals);
        (run.map_err(|e| e.to_string()).map(|_| st.out), used)
    }
}

/// A script's presentation module, Wasm or Rhai (a Wasm file starts with `\0asm`).
enum Kind { Wasm(Module), Rhai(RhaiModule) }
impl Kind {
    fn load(bytes: &[u8], owner: &str) -> Result<Self, String> {
        if bytes.starts_with(b"\0asm") { return Module::new(bytes, owner).map(Kind::Wasm); }
        let source = std::str::from_utf8(bytes).map_err(|_| "Presentation module is neither Wasm nor UTF-8 Rhai source".to_owned())?;
        RhaiModule::new(source, owner).map(Kind::Rhai)
    }
    fn deliver(&mut self, m: Vec<u8>) { match self { Kind::Wasm(k) => k.deliver([m]), Kind::Rhai(k) => k.deliver([m]) } }
    fn frame(&mut self, frame: Frame, room: usize, fuel: u64) -> (Result<FrameOut, String>, u64) {
        match self { Kind::Wasm(k) => k.frame(frame, room, fuel), Kind::Rhai(k) => k.frame(frame, room, fuel) }
    }
}

struct Entry { id: String, module: Kind, disabled: bool }

/// This machine's frame: the player's slot, the frame's seconds, the clock, the look, the mod
/// keys held now, sim steps per second (60 x speed alone), the window's logical size.
pub struct Input { pub slot: usize, pub dt: f64, pub now: f64, pub look: Option<[f32; 2]>, pub keys: u128, pub sps: f64, pub screen: [f32; 2] }

/// Every presentation module of the match's mods, on this machine.
#[derive(Default)]
pub struct Layer {
    session: u64,
    scripts: Vec<Entry>,
    /// Messages waiting for this player's next input batch (at most `ModMessage::MAX_BATCH`).
    outbox: Vec<ModMessage>,
    /// `send`s refused because the batch was full, since the mod set loaded.
    pub dropped: u64,
    /// Frames run, seconds spent in `on_frame`, the worst frame (RRBTD6_PRESENT_STATS prints them).
    pub stats: (u64, f64, f64),
    /// The most fuel (Rhai: operations) any one frame used (what to compare with `FRAME_FUEL`).
    pub peak_fuel: u64,
    /// This machine's mod camera and pointer lock as presentation modules set them. When it has a
    /// camera for the player's slot it replaces the sim modules' (`View::update`).
    pub camera: crate::mod_camera::Store,
    /// This machine's props of the presentation modules, by (script id, prop id): drawn beside the sim's
    /// (`Runtime::props`), never in the game, the checksum or a snapshot. Gone with the module set.
    pub props: std::collections::BTreeMap<(String, String), crate::mod_runtime::ModProp>,
}
/// What this frame's `on_frame`s asked for: the camera eye (the last script's wins), screen texts,
/// and looks / floating texts on entities (`Visuals::apply`).
#[derive(Default)]
pub struct Drawn { pub eye: Option<[f32; 3]>, pub texts: Vec<Text>, pub visuals: Vec<crate::mod_visual::Op>, pub effects: Vec<Effect> }

impl Layer {
    pub fn active(&self) -> bool { self.scripts.iter().any(|e| !e.disabled) }
    /// A new mod set (`Runtime::session`): fresh modules, an empty outbox.
    pub fn sync(&mut self, rt: &Runtime) {
        if rt.session == self.session { return; }
        *self = Layer { session: rt.session, ..Layer::default() };
        for (id, bytes) in &rt.frame_modules {
            match Kind::load(bytes, crate::mod_status::mod_of(id)) {
                Ok(module) => self.scripts.push(Entry { id: id.clone(), module, disabled: false }),
                Err(e) => eprintln!("Mod script {id}: presentation module not loaded: {e}"),
            }
        }
    }
    /// Applies a module's prop calls to this machine's props. Sim and presentation props share `MAX_PROPS`: a new one past it is dropped.
    fn apply_props(props: &mut std::collections::BTreeMap<(String, String), crate::mod_runtime::ModProp>, script: &str, ops: Vec<PropOp>, sim_props: usize) {
        for op in ops {
            match op {
                PropOp::Set(p) => {
                    let key = (script.to_owned(), p.id.clone());
                    if props.contains_key(&key) || sim_props + props.len() < crate::mod_runtime::MAX_PROPS { props.insert(key, p); }
                }
                PropOp::Remove(id) => { props.remove(&(script.to_owned(), id)); }
            }
        }
    }
    /// The messages for this player's input batch being sent now (in `send` order).
    pub fn take_messages(&mut self) -> Vec<ModMessage> { std::mem::take(&mut self.outbox) }
    /// Takes the sim modules' messages made in the steps since the last frame (`to_present`) to
    /// each one's module: they are read by `recv` in the frame after the step that made them.
    pub fn pull(&mut self, rt: &mut Runtime) {
        for (id, m) in std::mem::take(&mut rt.to_present) {
            if let Some(e) = self.scripts.iter_mut().find(|e| e.id == id && !e.disabled) { e.module.deliver(m); }
        }
    }
    /// Runs every `on_frame` against game `g`. Its looks go to `Visuals::apply` (the caller), its
    /// camera calls to `self.camera`.
    pub fn frame(&mut self, g: &crate::game::Game, input: &Input) -> Drawn {
        let rt = &g.mod_runtime;
        let shaders = Some((g.mod_shaders.clone(), g.mod_shader_data.clone()));
        let mut drawn = Drawn::default();
        let slot = input.slot.min(crate::mod_camera::SLOTS - 1);
        let [yaw, pitch] = input.look.map_or([f64::NAN; 2], |l| [l[0] as f64, l[1] as f64]);
        for k in 0..self.scripts.len() {
            if self.scripts[k].disabled { continue; }
            let p = rt.published.get(&self.scripts[k].id);
            let frame = Frame {
                nums: [input.dt, input.now, yaw, pitch, slot as f64, p.map_or(f64::NAN, |p| p.tick as f64), input.sps, input.screen[0] as f64, input.screen[1] as f64],
                keys: input.keys,
                published: p.map(|p| p.bytes.clone()),
                shaders: shaders.clone(),
                game: Some(GamePtr(g)),
            };
            let room = ModMessage::MAX_BATCH.saturating_sub(self.outbox.len());
            let e = &mut self.scripts[k];
            let t = std::time::Instant::now();
            let (out, fuel) = e.module.frame(frame, room, FRAME_FUEL);
            self.peak_fuel = self.peak_fuel.max(fuel);
            let secs = t.elapsed().as_secs_f64();
            self.stats = (self.stats.0 + 1, self.stats.1 + secs, self.stats.2.max(secs));
            match out {
                Ok(o) => {
                    if let Some(v) = o.eye { drawn.eye = Some(v.map(|v| v as f32)); }
                    drawn.texts.extend(o.texts);
                    drawn.visuals.extend(o.visuals);
                    drawn.effects.extend(o.effects);
                    Self::apply_props(&mut self.props, &e.id, o.props, rt.props.len());
                    for call in o.camera {
                        match call {
                            CameraCall::Set(r) => self.camera.camera("present", &r),
                            CameraCall::Reset => self.camera.reset(Some(slot as u8)),
                            CameraCall::Lock(on) => self.camera.lock("present", on, Some(slot as u8)),
                        }
                    }
                    self.dropped += o.dropped as u64;
                    self.outbox.extend(o.sent.into_iter().map(|bytes| ModMessage { to: e.id.clone(), bytes }));
                }
                // (A frame budget passed or a trap: only this module stops; the game goes on.)
                Err(err) => { e.disabled = true; self.camera.retain(|_| false); let id = e.id.clone(); self.props.retain(|(o, _), _| *o != id); eprintln!("Mod script {} presentation module disabled: {err}", e.id); }
            }
        }
        if std::env::var_os("RRBTD6_PRESENT_STATS").is_some() && self.stats.0 > 0 && self.stats.0.is_multiple_of(600) {
            eprintln!("present: {} calls, mean {:.1} us, worst {:.1} us, {} messages dropped", self.stats.0, self.stats.1 / self.stats.0 as f64 * 1e6, self.stats.2 * 1e6, self.dropped);
        }
        drawn
    }
}

/// The mod keys held on this machine now (bit = `mod_input` key code): one `is_key_down` (a
/// set lookup) per key, from a table built once.
pub fn keys_held() -> u128 {
    static TABLE: std::sync::OnceLock<Vec<(u8, macroquad::prelude::KeyCode)>> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| crate::mod_input::KEYS.iter().filter_map(|(c, _)| crate::mod_input::to_keycode(*c).map(|k| (*c, k))).collect());
    table.iter().filter(|(_, k)| macroquad::prelude::is_key_down(*k)).fold(0u128, |m, (c, _)| m | 1u128 << c)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(dt: f64) -> Frame { let mut nums = [0.0; FRAME_FIELDS]; nums[FRAME_DT] = dt; Frame { nums, ..Frame::default() } }
    // A presentation module in WAT: a block at `B` with every buffer registered, and `on_frame(dt)`.
    const B: usize = 1024;
    const INBOX_AT: usize = 2048;
    const INBOX_CAP: usize = 2048;
    const OUTBOX_AT: usize = 4096;
    const OUTBOX_CAP: usize = 8192;
    const CMD_AT: usize = 12288;
    const CMD_CAP: usize = 4096;
    const PUB_AT: usize = 16384;
    const PUB_CAP: usize = 1024;
    const TEX_AT: usize = 20480;
    const SCRATCH: usize = 30000;
    fn at(off: usize) -> usize { B + off }
    fn module(imports: &str, locals: &str, body: &str, data: &str) -> Vec<u8> {
        let reg: String = [(blk::PUBLISHED_PTR, PUB_AT), (blk::PUBLISHED_CAP, PUB_CAP), (blk::INBOX_PTR, INBOX_AT), (blk::INBOX_CAP, INBOX_CAP),
            (blk::OUTBOX_PTR, OUTBOX_AT), (blk::OUTBOX_CAP, OUTBOX_CAP), (blk::CMD_PTR, CMD_AT), (blk::CMD_CAP, CMD_CAP), (blk::TEX_PTR, TEX_AT)]
            .iter().map(|(o, v)| format!("(i32.store (i32.const {}) (i32.const {v}))", at(*o))).collect();
        wat::parse_str(format!(r#"(module {imports} (memory (export "memory") 1) {data}
            (func (export "rtd6_present") (result i32) {reg} (i32.const {B}))
            (func (export "on_frame") (param $dt f64) {locals} {body}))"#)).unwrap()
    }
    /// WAT: store u32 `v` in the block field `off`.
    fn put(off: usize, v: u32) -> String { format!("(i32.store (i32.const {}) (i32.const {}))", at(off), v as i32) }
    /// WAT: store f64 `v` in the block (`off`, in bytes).
    fn putf(off: usize, v: f64) -> String { format!("(f64.store (i32.const {}) (f64.const {}))", at(off), if v.is_nan() { "nan".to_owned() } else { format!("{v:?}") }) }
    /// WAT: static bytes at `addr`.
    fn bytes_at(addr: usize, b: &[u8]) -> String { format!("(data (i32.const {addr}) \"{}\")", b.iter().map(|x| format!("\\{x:02x}")).collect::<String>()) }
    /// One command record.
    fn cmd(op: u8, payload: &[u8]) -> Vec<u8> { let mut v = vec![op, 0]; v.extend((payload.len() as u16).to_le_bytes()); v.extend(payload); v }
    fn text_cmd(x: f32, y: f32, rgb: u32, size: f32, text: &str) -> Vec<u8> {
        let mut p = Vec::new();
        for v in [x.to_le_bytes(), y.to_le_bytes(), rgb.to_le_bytes(), size.to_le_bytes()] { p.extend(v); }
        p.extend(text.as_bytes());
        cmd(blk::CMD_TEXT, &p)
    }
    fn word(m: &[u8], at: usize) -> u32 { u32::from_le_bytes(m[at..at + 4].try_into().unwrap()) }
    /// A module that sends `cmds` (after `sets`), once.
    fn commands_module(cmds: &[u8]) -> Vec<u8> { module("", "", &put(blk::CMD_LEN, cmds.len() as u32), &bytes_at(CMD_AT, cmds)) }

    /// Only the presentation API links: anything else is refused at load, by name.
    #[test] fn sim_imports_are_refused_at_load() {
        // (`send`, `frame`... were imports once: they are in the block now.)
        for import in [r#"(import "rtd6" "command" (func (param i32 i32) (result i32)))"#, r#"(import "rtd6_present" "entity_set" (func))"#,
            r#"(import "rtd6_present" "send" (func (param i32 i32) (result i32)))"#, r#"(import "rtd6_present" "frame" (func (param i32) (result f64)))"#,
            r#"(import "env" "abort" (func))"#, r#"(import "rtd6_present" "shader_id" (memory 1))"#] {
            let wasm = wat::parse_str(format!(r#"(module {import} (func (export "on_frame") (param f64)))"#)).unwrap();
            let err = Module::new(&wasm, "m").err().unwrap_or_else(|| panic!("{import} linked"));
            assert!(err.starts_with("Presentation module imports ") && err.contains("may import only rtd6_present.{shader_id"), "{err}");
        }
        let none = wat::parse_str(r#"(module (func (export "on_tick")))"#).unwrap();
        assert!(Module::new(&none, "m").err().unwrap().contains("on_frame"));
        // The block: needed, 8-aligned and inside the memory.
        let no_block = wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "on_frame") (param f64)))"#).unwrap();
        assert!(Module::new(&no_block, "m").err().unwrap().contains("rtd6_present"));
        for at in [1001, 65536 - 100] {
            let wasm = wat::parse_str(format!(r#"(module (memory (export "memory") 1) (func (export "rtd6_present") (result i32) (i32.const {at})) (func (export "on_frame") (param f64)))"#)).unwrap();
            assert!(Module::new(&wasm, "m").err().unwrap().contains("block"), "{at}");
        }
        // The sim refuses the presentation imports by name too.
        let wasm = wat::parse_str(r#"(module (import "rtd6_present" "field" (func (param i32 i32) (result i32))))"#).unwrap();
        assert!(crate::mod_wasm::Script::new(&wasm, 2).err().unwrap().contains("presentation module"));
    }
    /// Messages to the sim: 256 bytes at most (a longer one is refused), the batch's room, then dropped and
    /// counted; the host zeroes the outbox, so a message is not sent twice.
    #[test] fn send_caps() {
        let mut out = vec![];
        let record = |out: &mut Vec<u8>, n: usize, first: u8| { out.extend((n as u32).to_le_bytes()); let mut m = vec![0u8; n]; m[0] = first; out.extend(m); };
        record(&mut out, 257, 99);
        for i in 0..18 { record(&mut out, 256, i); }
        let body = [put(blk::OUTBOX_LEN, out.len() as u32), put(blk::OUTBOX_COUNT, 19), putf(blk::EYE, 0.5), putf(blk::EYE + 8, 0.0), putf(blk::EYE + 16, 0.0), put(blk::FLAGS, blk::FLAG_EYE)].concat();
        let wasm = module("", "", &body, &bytes_at(OUTBOX_AT, &out));
        let mut m = Module::new(&wasm, "m").unwrap();
        let o = m.frame(frame(0.5), ModMessage::MAX_BATCH, FRAME_FUEL).0.unwrap();
        assert_eq!(o.eye, Some([0.5, 0.0, 0.0]));
        assert_eq!((o.sent.len(), o.dropped), (16, 2), "the 257-byte one is refused, not counted");
        assert!(o.sent.iter().enumerate().all(|(i, b)| b.len() == 256 && b[0] == i as u8), "in send order");
        let mem = m.memory();
        assert_eq!((word(&mem, at(blk::OUTBOX_LEN)), word(&mem, at(blk::OUTBOX_COUNT)), word(&mem, at(blk::FLAGS))), (0, 0, 0), "taken: zeroed");
        // The next frame, with 3 left in the batch, and the module told how many were dropped.
        let o = m.frame(frame(0.5), 3, FRAME_FUEL).0.unwrap();
        assert_eq!((o.sent.len(), o.dropped), (3, 15));
        assert_eq!(word(&m.memory(), at(blk::DROPPED)), 2, "the last frame's drops, for the module to see");
        // The wire refuses what the host never sends.
        let msg = |n: usize| ModMessage { to: "m:s".into(), bytes: vec![0; n] };
        assert!(ModMessage::batch_valid(&vec![msg(256); 16]));
        assert!(!ModMessage::batch_valid(&vec![msg(256); 17]));
        assert!(!ModMessage::batch_valid(&[msg(257)]));
        let json = serde_json::to_string(&msg(257)).unwrap();
        assert!(serde_json::from_str::<ModMessage>(&json).is_err(), "too long on the wire");
        assert_eq!(serde_json::from_str::<ModMessage>(&serde_json::to_string(&msg(256)).unwrap()).unwrap(), msg(256));
    }
    /// The sim module's messages arrive in the inbox array, in order, as many as fit; the rest wait.
    #[test] fn inbox_is_filled_in_order_and_keeps_what_does_not_fit() {
        let mut m = Module::new(&module("", "", "", ""), "m").unwrap();
        m.deliver([vec![1, 2, 3], vec![4], vec![5, 6]]);
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        let mem = m.memory();
        assert_eq!((word(&mem, at(blk::INBOX_LEN)), word(&mem, at(blk::INBOX_COUNT))), (18, 3));
        assert_eq!(&mem[INBOX_AT..INBOX_AT + 18], [3, 0, 0, 0, 1, 2, 3, 1, 0, 0, 0, 4, 2, 0, 0, 0, 5, 6]);
        // 30 messages of 100 bytes (104 each in the array): 19 fit the 2,048 bytes, then 11.
        m.deliver((0..30u8).map(|i| vec![i; 100]));
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        let mem = m.memory();
        assert_eq!((word(&mem, at(blk::INBOX_COUNT)), word(&mem, at(blk::INBOX_LEN))), (19, 19 * 104));
        assert_eq!(mem[INBOX_AT + 4], 0);
        assert_eq!(mem[INBOX_AT + 18 * 104 + 4], 18);
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        let mem = m.memory();
        assert_eq!((word(&mem, at(blk::INBOX_COUNT)), mem[INBOX_AT + 4]), (11, 19));
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!((word(&m.memory(), at(blk::INBOX_COUNT)), word(&m.memory(), at(blk::INBOX_LEN))), (0, 0));
        // (The queue keeps the newest 64.)
        m.deliver((0..70u8).map(|i| vec![i]));
        assert_eq!(m.inbox.len(), INBOX);
        assert_eq!(m.inbox.front(), Some(&vec![6]));
    }
    /// The camera and eye slots (latest wins, once), the camera commands, text; reads find nothing without a game.
    #[test] fn camera_eye_and_commands() {
        let mut cmds = cmd(blk::CMD_CAMERA_RESET, &[]);
        cmds.extend(cmd(blk::CMD_POINTER_LOCK, &[1]));
        cmds.extend(text_cmd(8.0, 8.5, 0xff0000, 16.0, "hi"));
        let sets = [putf(blk::CAMERA, 0.0), putf(blk::CAMERA + 8, 10.0), putf(blk::CAMERA + 16, 0.0), putf(blk::CAMERA + 24, f64::NAN), putf(blk::CAMERA + 32, -30.0), putf(blk::CAMERA + 40, 60.0),
            putf(blk::EYE, 1.0), putf(blk::EYE + 8, 2.0), putf(blk::EYE + 16, 3.0), put(blk::FLAGS, blk::FLAG_CAMERA | blk::FLAG_LOOK | blk::FLAG_EYE), put(blk::CMD_LEN, cmds.len() as u32)].concat();
        let body = format!("(if (f64.eq (local.get $dt) (f64.const 0)) (then {sets})) (f64.store (i32.const {SCRATCH}) (call $get (i64.const 1) (i32.const 12)))");
        let wasm = module(r#"(import "rtd6_present" "entity_get" (func $get (param i64 i32) (result f64)))"#, "", &body, &bytes_at(CMD_AT, &cmds));
        let mut m = Module::new(&wasm, "m").unwrap();
        let out = m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(out.eye, Some([1.0, 2.0, 3.0]));
        assert_eq!((out.texts.len(), out.texts[0].text.as_str(), out.texts[0].at, out.texts[0].rgb, out.texts[0].size), (1, "hi", [8.0, 8.5], [255, 0, 0], 16.0));
        match (&out.camera[..], out.camera.len()) {
            ([CameraCall::Reset, CameraCall::Lock(true), CameraCall::Set(r)], 3) => {
                assert_eq!((r.eye, r.yaw, r.pitch, r.mode, r.blend_ticks), ([0.0, 10.0, 0.0], None, Some(-30.0), crate::mod_camera::Mode::Look, 0));
            }
            other => panic!("{other:?}"),
        }
        assert!(f64::from_le_bytes(m.memory()[SCRATCH..SCRATCH + 8].try_into().unwrap()).is_nan(), "no game: nothing found");
        // Taken once: the next frame (the module sets nothing) has no camera, eye or text.
        let out = m.frame(frame(1.0), 16, FRAME_FUEL).0.unwrap();
        assert!(out.camera.is_empty() && out.eye.is_none() && out.texts.is_empty());
        // A camera with a NaN eye is refused (as is a non-finite eye).
        let body = [putf(blk::CAMERA, f64::NAN), putf(blk::CAMERA + 40, 60.0), putf(blk::EYE, f64::INFINITY), put(blk::FLAGS, blk::FLAG_CAMERA | blk::FLAG_EYE)].concat();
        let out = Module::new(&module("", "", &body, ""), "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert!(out.camera.is_empty() && out.eye.is_none());
    }
    /// Screen text is checked like the old call was; commands past what a frame may do are dropped; a block
    /// that lies about itself disables the module (an error, like a trap).
    #[test] fn commands_and_blocks_are_checked() {
        // Text: size, NaN, a control character, too long, not UTF-8: skipped; 64 kept.
        let mut cmds = text_cmd(0.0, 0.0, 0, 3.0, "small");
        cmds.extend(text_cmd(f32::NAN, 0.0, 0, 16.0, "nan"));
        cmds.extend(text_cmd(0.0, 0.0, 0, 16.0, "tab\t"));
        cmds.extend(text_cmd(0.0, 0.0, 0, 16.0, &"x".repeat(TEXT_BYTES + 1)));
        let mut bad = text_cmd(0.0, 0.0, 0, 16.0, "");
        bad.extend([0xff, 0xfe]);
        bad[2] += 2;
        cmds.extend(bad);
        for i in 0..70 { cmds.extend(text_cmd(i as f32, 0.0, 0x00ff00, 12.0, "ok")); }
        let out = Module::new(&commands_module(&cmds), "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!((out.texts.len(), out.texts[0].at, out.texts[63].at, out.texts[0].rgb), (MAX_TEXTS, [0.0, 0.0], [63.0, 0.0], [0, 255, 0]));
        // Camera resets and locks are capped; looks and floating text without a game do nothing.
        let mut cmds = Vec::new();
        for _ in 0..40 { cmds.extend(cmd(blk::CMD_CAMERA_RESET, &[])); }
        cmds.extend(cmd(blk::CMD_HIDE, &1i64.to_le_bytes()));
        cmds.extend(cmd(blk::CMD_FLOAT, &[1, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, b'h', b'i']));
        cmds.extend(cmd(blk::CMD_SHOW, &[1, 0, 0, 0, 0, 0, 0, 0, 0xff]));
        let out = Module::new(&commands_module(&cmds), "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!((out.camera.len(), out.visuals.len()), (MAX_CAMERA_CALLS, 0));
        // Malformed: each disables the module with a reason.
        let run = |wasm: Vec<u8>| Module::new(&wasm, "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.expect_err("disabled");
        assert!(run(commands_module(&cmd(99, &[]))).contains("command 99"));
        assert!(run(commands_module(&[1, 0, 200, 0, 0])).contains("ends inside a command"), "payload past the array");
        assert!(run(commands_module(&[1, 0, 0])).contains("ends inside a command"), "half a header");
        assert!(run(commands_module(&cmd(blk::CMD_TEXT, &[0; 4]))).contains("command 1"), "a text without its fields");
        let outbox = |len: u32, count: u32, ptr: u32, cap: u32| module("", "", &[put(blk::OUTBOX_LEN, len), put(blk::OUTBOX_COUNT, count), put(blk::OUTBOX_PTR, ptr), put(blk::OUTBOX_CAP, cap)].concat(), &bytes_at(OUTBOX_AT, &[200, 0, 0, 0]));
        assert!(run(outbox(9000, 1, OUTBOX_AT as u32, OUTBOX_CAP as u32)).contains("outbox"), "longer than its buffer");
        assert!(run(outbox(8, 5, OUTBOX_AT as u32, 8)).contains("outbox"), "more messages than fit its length");
        assert!(run(outbox(8, 1, 65_530, 100)).contains("outside its memory"), "past the memory");
        assert!(run(outbox(4, 1, OUTBOX_AT as u32, 100)).contains("inside a message"), "a length (200) with no bytes after it");
        assert!(run(module("", "", &put(blk::CMD_LEN, blk::BUFFER_MAX as u32 + 1), "")).contains("command array"));
        assert!(run(module("", "", &[put(blk::CMD_PTR, 65_535), put(blk::CMD_CAP, 100), put(blk::CMD_LEN, 100)].concat(), "")).contains("outside its memory"));
        // A trap in on_frame is an error too, and the fuel stops a loop.
        assert!(run(module("", "", "unreachable", "")).contains("unreachable"));
    }
    /// The dirty texel range and the set uniforms are copied once (the host zeroes them), and only inside the texture.
    #[test] fn shader_ranges_and_uniforms_are_copied_once() {
        let decl: crate::mod_shaders::Decl = serde_json::from_value(serde_json::json!({"owner": "m", "name": "M", "targets": {},
            "data": [{"name": "glow", "size": [8, 1]}], "uniforms": ["Glow"]})).unwrap();
        let decls = Arc::new(vec![decl]);
        let shared = crate::mod_shaders::staging(&decls);
        let texels: Vec<u8> = (0..32).collect();
        let case = |lo: u32, hi: u32| [put(blk::TEX_LO, lo), put(blk::TEX_HI, hi), put(blk::UNIFORM_MASK, 0b11)].concat();
        let uniform = format!("(f32.store (i32.const {}) (f32.const 1)) (f32.store (i32.const {}) (f32.const 0.5)) (f32.store (i32.const {}) (f32.const 1))", at(blk::UNIFORMS), at(blk::UNIFORMS + 4), at(blk::UNIFORMS + 12));
        let body = format!("(if (f64.eq (local.get $dt) (f64.const 0)) (then {} {uniform})) (if (f64.eq (local.get $dt) (f64.const 1)) (then {}))", case(2, 5), case(6, 9));
        let mut m = Module::new(&module("", "", &body, &bytes_at(TEX_AT, &texels)), "m").unwrap();
        let frame_with = |dt: f64| { let mut f = frame(dt); f.shaders = Some((decls.clone(), shared.clone())); f };
        m.frame(frame_with(0.0), 16, FRAME_FUEL).0.unwrap();
        {
            let s = shared.lock().unwrap();
            let t = &s.mods["m"];
            assert_eq!(&t.tex[0].bytes[..8], &[0; 8], "outside the range: untouched");
            assert_eq!(&t.tex[0].bytes[8..20], &texels[8..20]);
            assert_eq!(&t.tex[0].bytes[20..], &[0; 12]);
            assert_eq!((t.tex[0].dirty, t.uniforms[0]), (Some((2, 4)), [1.0, 0.5, 0.0, 1.0]));
        }
        // Next frame the module sets nothing: the range was zeroed, so nothing is copied again.
        shared.lock().unwrap().mods.get_mut("m").unwrap().tex[0].bytes.fill(99);
        m.frame(frame_with(2.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(shared.lock().unwrap().mods["m"].tex[0].bytes[10], 99);
        // A range past the texture's 8 texels (and uniform 1, which is not declared) is skipped.
        m.frame(frame_with(1.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(shared.lock().unwrap().mods["m"].tex[0].bytes[24..], [99; 8]);
        // With no shader data in the frame (a test, or a mod without any) the ranges are just dropped.
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
    }
    /// The published buffer is copied when it is a new one; its length is always there; too big for the buffer: not written.
    #[test] fn published_is_copied_when_it_changes() {
        // Each frame the module notes the first byte of the buffer and frame's length, then clears the byte.
        let body = format!("(i32.store8 (i32.const {SCRATCH}) (i32.add (i32.load8_u (i32.const {})) (i32.load8_u (i32.const {SCRATCH})))) (i32.store8 (i32.const {PUB_AT}) (i32.const 0)) (i32.store (i32.const {}) (i32.load (i32.const {})))",
            PUB_AT, SCRATCH + 4, at(blk::PUBLISHED_LEN));
        let mut m = Module::new(&module("", "", &body, ""), "m").unwrap();
        let with = |p: Option<Arc<[u8]>>| Frame { published: p, ..frame(0.0) };
        let a: Arc<[u8]> = Arc::from(&[7u8; 4][..]);
        let seen = |m: &Module| { let mem = m.memory(); (mem[SCRATCH], word(&mem, SCRATCH + 4)) };
        m.frame(with(None), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(seen(&m), (0, u32::MAX), "none yet");
        m.frame(with(Some(a.clone())), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(seen(&m), (7, 4), "a new buffer is copied in");
        m.frame(with(Some(a.clone())), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(seen(&m), (7, 4), "the same one is not copied again (the cleared byte stays cleared)");
        m.frame(with(Some(Arc::from(&[9u8; 4][..]))), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(seen(&m), (16, 4), "another one is (7 + 9 seen so far)");
        let big: Arc<[u8]> = Arc::from(vec![5u8; PUB_CAP + 1]);
        m.frame(with(Some(big)), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(seen(&m), (16, PUB_CAP as u32 + 1), "its length, nothing written");
    }
    /// The frame's numbers and keys are in the block.
    #[test] fn frame_numbers_and_keys_are_in_the_block() {
        let mut m = Module::new(&module("", "", "", ""), "m").unwrap();
        let mut f = frame(1.0 / 60.0);
        f.nums = [1.0 / 60.0, 12.5, 30.0, -10.0, 2.0, f64::NAN, 60.0, 800.0, 600.0];
        f.keys = 1 << 70 | 5;
        m.frame(f, 16, FRAME_FUEL).0.unwrap();
        let mem = m.memory();
        let f64_at = |at: usize| f64::from_le_bytes(mem[at..at + 8].try_into().unwrap());
        assert_eq!((f64_at(at(blk::NUMS)), f64_at(at(blk::NUMS + 8)), f64_at(at(blk::NUMS + 32)), f64_at(at(blk::NUMS + 64))), (1.0 / 60.0, 12.5, 2.0, 600.0));
        assert!(f64_at(at(blk::NUMS + 40)).is_nan());
        assert_eq!((u64::from_le_bytes(mem[at(blk::KEYS)..at(blk::KEYS) + 8].try_into().unwrap()), u64::from_le_bytes(mem[at(blk::KEYS) + 8..at(blk::KEYS) + 16].try_into().unwrap())), (5, 1 << 6));
        let n = word(&mem, at(blk::FRAME_NO));
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(word(&m.memory(), at(blk::FRAME_NO)), n + 1);
    }
    /// What the interface costs per rendered frame, through the block with the host's real work
    /// (`Module::frame`: write the block, run, read it back, copy the dirty texels). The same frame
    /// the per-item interface was measured on (9 frame fields, 6 keys, the published buffer, 8 messages
    /// of 32 bytes, 4 texts, 4 texels with their dirty range and a uniform): that took 1,230 ns
    /// (33 host calls, 359 fuel). `cargo test --release -p btd6-game --bin btd6-game
    /// presentation_interface_cost -- --ignored --nocapture`.
    #[test] #[ignore = "timing"] fn presentation_interface_cost() {
        let decl: crate::mod_shaders::Decl = serde_json::from_value(serde_json::json!({"owner": "m", "name": "M", "targets": {},
            "data": [{"name": "glow", "size": [8, 1]}], "uniforms": ["Glow"]})).unwrap();
        let decls = Arc::new(vec![decl]);
        let shared = crate::mod_shaders::staging(&decls);
        let published: Arc<[u8]> = Arc::from(&[7u8; 96][..]);
        let looped = |name: &str, n: u32, body: &str| format!(
            "(local.set $i (i32.const 0)) (loop $l{name} {body} (local.set $i (i32.add (local.get $i) (i32.const 1))) (br_if $l{name} (i32.lt_u (local.get $i) (i32.const {n}))))");
        // The guest's side: read 9 fields and 6 keys, 8 messages of 32 bytes appended in place, 4 texts of 5 bytes, 4 texels, a uniform.
        let body = format!(r#"(local $i i32) (local $acc f64) (local $keys i64) (local $len i32) (local $at i32)
            {} (local.set $keys (i64.load (i32.const {})))
            {}
            (local.set $len (i32.const 0))
            {}
            {} {} {}
            (local.set $len (i32.const 0))
            {}
            {} {}
            {} {} {} {}
            (f64.store (i32.const {SCRATCH}) (local.get $acc))"#,
            (0..9).map(|k| format!("(local.set $acc (f64.add (local.get $acc) (f64.load (i32.const {}))))", at(blk::NUMS) + 8 * k)).collect::<String>(),
            at(blk::KEYS),
            (0..6).map(|k| format!("(local.set $acc (f64.add (local.get $acc) (f64.convert_i64_u (i64.and (i64.shr_u (local.get $keys) (i64.const {k})) (i64.const 1)))))")).collect::<String>(),
            looped("s", 8, &format!("(i32.store (i32.add (i32.const {OUTBOX_AT}) (local.get $len)) (i32.const 32)) (memory.copy (i32.add (i32.const {}) (local.get $len)) (i32.const 0) (i32.const 32)) (local.set $len (i32.add (local.get $len) (i32.const 36)))", OUTBOX_AT + 4)),
            put(blk::OUTBOX_LEN, 8 * 36), put(blk::OUTBOX_COUNT, 8), "",
            looped("t", 4, &format!("(local.set $at (i32.add (i32.const {CMD_AT}) (local.get $len))) (i32.store (local.get $at) (i32.const {})) (f32.store offset=4 (local.get $at) (f32.const 8)) (f32.store offset=8 (local.get $at) (f32.const 8)) (i32.store offset=12 (local.get $at) (i32.const 16777215)) (f32.store offset=16 (local.get $at) (f32.const 16)) (memory.copy (i32.add (local.get $at) (i32.const 20)) (i32.const 0) (i32.const 5)) (local.set $len (i32.add (local.get $len) (i32.const 25)))", u32::from_le_bytes([blk::CMD_TEXT, 0, 21, 0]))),
            put(blk::CMD_LEN, 4 * 25), "",
            (0..4).map(|k| format!("(i32.store (i32.const {}) (i32.const {}))", TEX_AT + 4 * k, k + 1)).collect::<String>(),
            put(blk::TEX_LO, 0), put(blk::TEX_HI, 4),
            format!("(f32.store (i32.const {}) (f32.const 1)) (f32.store (i32.const {}) (f32.const 1))", at(blk::UNIFORMS), at(blk::UNIFORMS + 12)));
        let body = format!("{body} {}", put(blk::UNIFORM_MASK, 1));
        let mut m = Module::new(&module("", "", &body, &bytes_at(0, b"hello")), "m").unwrap();
        let frame_of = |i: u32| { let mut f = frame(1.0 / 60.0); f.nums[FRAME_TIME] = i as f64 / 60.0; f.keys = 0b101010; f.published = Some(published.clone()); f.shaders = Some((decls.clone(), shared.clone())); f };
        const N: u32 = 20_000;
        for i in 0..1000 { m.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        let t = std::time::Instant::now();
        let (mut sent, mut texts, mut fuel) = (0, 0, 0);
        for i in 0..N { let (out, f) = m.frame(frame_of(i), 16, FRAME_FUEL); let out = out.unwrap(); sent += out.sent.len(); texts += out.texts.len(); fuel = f; }
        let ns = t.elapsed().as_nanos() / N as u128;
        assert_eq!((sent, texts), (8 * N as usize, 4 * N as usize));
        println!("the block interface, 0 host calls: {ns} ns a frame (the host's work included), {fuel} fuel; per-item calls were 1,230 ns, 359 fuel");
        // The floor: the same frame handed to a module that does nothing (the host writes the block, calls, reads it, zeroes it).
        let mut idle = Module::new(&module("", "", "", &bytes_at(0, b"hello")), "m").unwrap();
        for i in 0..1000 { idle.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        let t = std::time::Instant::now();
        for i in 0..N { idle.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        println!("the floor, an idle module: {} ns a frame", t.elapsed().as_nanos() / N as u128);
        // The guest's work alone: the same body, but it never reports what it wrote, so the host has nothing to read back.
        let quiet = [put(blk::OUTBOX_LEN, 8 * 36), put(blk::OUTBOX_COUNT, 8), put(blk::CMD_LEN, 4 * 25), put(blk::TEX_LO, 0), put(blk::TEX_HI, 4), put(blk::UNIFORM_MASK, 1)]
            .iter().fold(body.clone(), |b, p| b.replace(p.as_str(), ""));
        assert_ne!(quiet, body);
        let mut q = Module::new(&module("", "", &quiet, &bytes_at(0, b"hello")), "m").unwrap();
        for i in 0..1000 { q.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        let t = std::time::Instant::now();
        let mut fuel = 0;
        for i in 0..N { fuel = q.frame(frame_of(i), 16, FRAME_FUEL).1; }
        println!("the guest's work alone, nothing reported: {} ns a frame, {fuel} fuel", t.elapsed().as_nanos() / N as u128);
    }
    /// Research: what a Rhai presentation module would cost a frame (the same 33-item frame as
    /// `presentation_interface_cost`, as registered functions; then an arithmetic body). `cargo test
    /// --release -p btd6-game --bin btd6-game rhai_presentation_cost -- --ignored --nocapture`.
    #[test] #[ignore = "timing"] fn rhai_presentation_cost() {
        use rhai::{Dynamic, Engine, Scope, AST};
        use std::sync::{Arc, Mutex};
        #[derive(Default)] struct Out { sent: Vec<Vec<u8>>, texts: usize, camera: [f64; 3], shader: usize }
        let out = Arc::new(Mutex::new(Out::default()));
        let mut e = Engine::new();
        e.set_max_operations(1_000_000).set_max_call_levels(16).set_max_expr_depths(32, 32).set_max_string_size(8192).set_max_array_size(8192).set_max_map_size(8192);
        e.disable_symbol("eval");
        e.register_fn("frame", |i: i64| i as f64 * 0.5);
        e.register_fn("key_held", |i: i64| i % 2 == 0);
        e.register_fn("published", |_n: i64| rhai::Blob::from(vec![7u8; 96]));
        let o = out.clone(); e.register_fn("send", move |b: rhai::Blob| { o.lock().unwrap().sent.push(b.to_vec()); 0_i64 });
        let o = out.clone(); e.register_fn("overlay_text", move |_x: f64, _y: f64, t: &str, _c: i64, _s: f64| { o.lock().unwrap().texts += t.len(); 0_i64 });
        let o = out.clone(); e.register_fn("camera", move |x: f64, y: f64, z: f64| { o.lock().unwrap().camera = [x, y, z]; 0_i64 });
        let o = out.clone(); e.register_fn("shader_texel", move |_n: &str, i: i64, _r: i64, _g: i64, _b: i64, _a: i64| { o.lock().unwrap().shader += i as usize; 0_i64 });
        let time = |src: &str| {
            let ast: AST = e.compile(src).unwrap();
            let mut scope = Scope::new();
            let mut state = Dynamic::from(rhai::Map::new());
            const N: u32 = 20_000;
            let mut run = |i: u32| {
                out.lock().unwrap().sent.clear();
                let _ = e.call_fn_with_options::<Dynamic>(rhai::CallFnOptions::new().eval_ast(false).rewind_scope(true).bind_this_ptr(&mut state), &mut scope, &ast, "on_frame", (i as f64 / 60.0,)).unwrap();
            };
            for i in 0..1000 { run(i); }
            let t = std::time::Instant::now();
            for i in 0..N { run(i); }
            t.elapsed().as_nanos() / N as u128
        };
        let empty = time("fn on_frame(dt) { }");
        let frame33 = time(r#"
            fn on_frame(dt) {
                let acc = 0.0;
                for i in 0..9 { acc += frame(i); }
                for i in 0..6 { if key_held(i) { acc += 1.0; } }
                let p = published(96);
                let b = blob(32, 1);
                for i in 0..8 { send(b); }
                for i in 0..4 { overlay_text(8.0, 8.0, "hello", 16777215, 16.0); }
                for i in 0..4 { shader_texel("glow", i, 1, 2, 3, 4); }
                camera(acc, 2.0, 3.0);
            }"#);
        let arith = time(r#"
            fn on_frame(dt) {
                let x = 0.0; let y = 1.0;
                for i in 0..40 { x += y * dt; y = y * 0.99 + x * 0.01; if x > 100.0 { x = 0.0; } }
                this.x = x;
            }"#);
        println!("rhai on_frame: empty {empty} ns; 33-item frame (registered fns) {frame33} ns; 40-iteration arithmetic loop (~400 ops) {arith} ns");
    }
    /// A Rhai presentation module: state in `this`, what it shows and sends, what it reads, `recv`.
    #[test] fn rhai_module_runs_on_frame() {
        let src = r#"
            fn on_frame(dt) {
                this.n = if this.n == () { 1 } else { this.n + 1 };
                overlay_text(8, 8.5, "frames " + this.n, 0xff0000, 16);
                send(blob(4, this.n));
                if key_held(1) { eye(1, 2, 3); }
                let p = published();
                if p != () { overlay_text(0, 0, "pub " + p.len(), 0xffffff, 12); }
                let m = recv();
                if m != () { overlay_text(0, 20, "got " + m[0], 0xffffff, 12); }
                camera(0, 10, 0, (), -30, 60, true);
                camera_reset();
                pointer_lock(true);
            }"#;
        let mut m = RhaiModule::new(src, "m").unwrap();
        m.deliver([vec![9u8, 9]]);
        let mut f = frame(1.0 / 60.0);
        f.keys = 0b10;
        f.published = Some(Arc::from(&[1u8, 2, 3][..]));
        let (out, ops) = m.frame(f.clone(), 16, FRAME_FUEL);
        let out = out.unwrap();
        assert!(ops > 10 && ops < RHAI_OPS, "{ops}");
        assert_eq!(out.texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["frames 1", "pub 3", "got 9"]);
        assert_eq!(out.texts[0].at, [8.0, 8.5]);
        assert_eq!(out.texts[0].rgb, [255, 0, 0]);
        assert_eq!((out.sent, out.eye), (vec![vec![1u8; 4]], Some([1.0, 2.0, 3.0])));
        match (&out.camera[0], &out.camera[1], &out.camera[2]) {
            (CameraCall::Set(r), CameraCall::Reset, CameraCall::Lock(true)) => assert_eq!((r.eye, r.yaw, r.pitch), ([0.0, 10.0, 0.0], None, Some(-30.0))),
            other => panic!("{other:?}"),
        }
        // `this` keeps its state, the message was taken off, and a full batch refuses `send`.
        let out = m.frame(f.clone(), 0, FRAME_FUEL).0.unwrap();
        assert_eq!(out.texts[0].text, "frames 2");
        assert!(out.sent.is_empty() && out.dropped == 1 && out.texts.len() == 2);
    }
    /// The sim engine's writes are not in a presentation module, and a frame is over budget past `RHAI_OPS`.
    #[test] fn rhai_module_is_limited() {
        for call in ["damage(1, 5, \"x\", 0)", "set(1, \"bloon.hp\", 1)", "spawn_projectile(\"p\", 0, 0, 0)", "apply(1, \"s\", 1)", "shader_write(0)"] {
            let mut m = RhaiModule::new(&format!("fn on_frame(dt) {{ {call}; }}"), "m").unwrap();
            let err = m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap_err();
            assert!(err.contains("not found"), "{call}: {err}");
        }
        assert!(RhaiModule::new("fn on_frame(dt) { this.x = ; }", "m").is_err());
        assert!(RhaiModule::new("fn other(dt) { }", "m").err().is_some_and(|e| e.contains("on_frame")));
        assert!(RhaiModule::new(&" ".repeat(RHAI_MAX_BYTES + 1), "m").is_err());
        let mut spin = RhaiModule::new("fn on_frame(dt) { loop { } }", "m").unwrap();
        let (r, ops) = spin.frame(frame(0.0), 16, FRAME_FUEL);
        assert!(r.is_err() && ops >= RHAI_OPS, "{ops}");
        // (The next frame starts with a full budget.)
        let mut ok = RhaiModule::new("fn on_frame(dt) { for i in 0..100 { } }", "m").unwrap();
        for _ in 0..3 { assert!(ok.frame(frame(0.0), 16, FRAME_FUEL).0.is_ok()); }
    }
    /// Shader data from Rhai: texels and uniforms by declared name, only this mod's.
    #[test] fn rhai_module_writes_shader_data() {
        let decl: crate::mod_shaders::Decl = serde_json::from_value(serde_json::json!({"owner": "m", "name": "M", "targets": {},
            "data": [{"name": "glow", "size": [8, 1]}], "uniforms": ["Glow"]})).unwrap();
        let decls = Arc::new(vec![decl]);
        let shared = crate::mod_shaders::staging(&decls);
        let mut m = RhaiModule::new(r#"
            fn on_frame(dt) {
                this.codes = [shader_texel("glow", 2, 1, 2, 3, 4), shader_texel("glow", 8, 1, 2, 3, 4), shader_texel("nope", 0, 1, 2, 3, 4),
                    shader_texels("glow", 4, blob(8, 7)), shader_uniform("Glow", 1, 0.5, 0, 1), shader_uniform("Nope", 1, 0, 0, 1)];
                overlay_text(0, 0, this.codes.to_string(), 0, 12);
            }"#, "m").unwrap();
        let mut f = frame(0.0);
        f.shaders = Some((decls.clone(), shared.clone()));
        let out = m.frame(f, 16, FRAME_FUEL).0.unwrap();
        assert_eq!(out.texts[0].text, "[0, 2, 2, 0, 0, 2]");
        let s = shared.lock().unwrap();
        let t = &s.mods["m"];
        assert_eq!(&t.tex[0].bytes[8..12], &[1, 2, 3, 4]);
        assert_eq!(&t.tex[0].bytes[16..24], &[7; 8]);
        assert_eq!(t.tex[0].dirty, Some((2, 5)));
        assert_eq!(t.uniforms[0], [1.0, 0.5, 0.0, 1.0]);
    }
    /// The Rhai example on the website's Presentation page (`website/doc_snippets.py`) compiles and runs.
    #[test] fn doc_rhai_example_runs() {
        let snippets = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../website/doc_snippets.py")).unwrap();
        let src = snippets.split("PRESENT_RHAI = '''").nth(1).and_then(|s| s.split("'''").next()).expect("PRESENT_RHAI");
        // (Its entity reads need a game, `rhai_presentation_module_reads_and_shows_without_touching_the_game`; without one it stops at the first.)
        let mut m = RhaiModule::new(src, "m").unwrap();
        let err = m.frame(frame(1.0 / 60.0), 16, FRAME_FUEL).0.unwrap_err();
        assert!(err.contains("needs api_version 2"), "{err}");
    }
    fn prop_cmd(id: &str, asset: &str, pos: [f32; 3], rot: f32, scale: f32, visible: bool, anim: &str) -> Vec<u8> {
        let mut p: Vec<u8> = pos.iter().chain([&rot, &scale]).flat_map(|v| v.to_le_bytes()).collect();
        p.extend((visible as u32).to_le_bytes());
        for l in [id.len(), asset.len(), anim.len(), 0] { p.extend((l as u16).to_le_bytes()); }
        p.extend(id.as_bytes()); p.extend(asset.as_bytes()); p.extend(anim.as_bytes());
        cmd(blk::CMD_PROP, &p)
    }
    fn effect_cmd(pos: [f32; 2], fx: &str, scale: f32) -> Vec<u8> {
        let mut p: Vec<u8> = pos.iter().chain([&scale]).flat_map(|v| v.to_le_bytes()).collect();
        p.extend(fx.as_bytes());
        cmd(blk::CMD_SPAWN_EFFECT, &p)
    }
    /// `spawn_effect`, `prop` and `remove_prop` from Wasm: decoded, checked like the sim's, capped per frame, and
    /// their results are only in `FrameOut` (the layer applies them on this machine).
    #[test] fn effect_and_prop_commands_decode_and_are_checked() {
        let good = prop_cmd("p1", "mod:m/block", [1.0, 2.0, 3.0], 90.0, 2.0, false, "Idle");
        let mut cmds = good.clone();
        cmds.extend(effect_cmd([5.0, 6.0], "BlockBreak", 1.5));
        cmds.extend(cmd(blk::CMD_REMOVE_PROP, b"gone"));
        // Refused without a result: a base-game asset, a bad id, NaN, a scale out of range, an empty effect, an effect too far.
        for bad in [prop_cmd("p", "Tower", [0.0; 3], 0.0, 1.0, true, ""), prop_cmd("", "mod:m/a", [0.0; 3], 0.0, 1.0, true, ""), prop_cmd("a b", "mod:m/a", [0.0; 3], 0.0, 1.0, true, ""),
            prop_cmd("p", "mod:m/a", [f32::NAN, 0.0, 0.0], 0.0, 1.0, true, ""), prop_cmd("p", "mod:m/a", [0.0; 3], 0.0, 51.0, true, ""), prop_cmd("p", "mod:m/a", [3000.0, 0.0, 0.0], 0.0, 1.0, true, ""),
            effect_cmd([0.0, 0.0], "", 1.0), effect_cmd([0.0, 0.0], "Fx", 0.0), effect_cmd([f32::INFINITY, 0.0], "Fx", 1.0), cmd(blk::CMD_REMOVE_PROP, b"")] { cmds.extend(bad); }
        let out = Module::new(&commands_module(&cmds), "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(out.props.len(), 2, "{:?}", out.props);
        match &out.props[0] { PropOp::Set(p) => assert_eq!((p.owner.as_str(), p.id.as_str(), p.asset.as_str(), p.pos, p.rot, p.scale, p.anim.as_str(), p.visible), ("m", "p1", "mod:m/block", [1.0, 2.0, 3.0], 90.0, 2.0, "Idle", false)), o => panic!("{o:?}") }
        assert_eq!(out.props[1], PropOp::Remove("gone".into()));
        assert_eq!(out.effects, vec![([5.0, 6.0], "BlockBreak".to_owned(), 1.5)]);
        // Lengths that do not add up are dropped; they do not disable the module.
        let mut short = good.clone(); short.truncate(short.len() - 2); short[2] -= 2;
        let out = Module::new(&commands_module(&short), "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert!(out.props.is_empty());
        // Past the frame's caps the rest are dropped.
        let mut many = Vec::new();
        for i in 0..MAX_PROP_OPS + 5 { many.extend(prop_cmd(&format!("p{i}"), "mod:m/a", [0.0; 3], 0.0, 1.0, true, "")); }
        for _ in 0..MAX_EFFECTS + 5 { many.extend(effect_cmd([0.0, 0.0], "Fx", 1.0)); }
        let out = Module::new(&commands_module(&many), "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!((out.props.len(), out.effects.len()), (MAX_PROP_OPS, MAX_EFFECTS));
    }
    /// The Rhai twins: `spawn_effect`, `prop`, `remove_prop`, with result codes.
    #[test] fn rhai_effect_and_prop_calls() {
        let src = r#"fn on_frame(dt) {
            this.codes = [spawn_effect(1, 2.5, "BlockBreak", 1), spawn_effect(0, 0, "", 1), prop("p", "mod:m/a", 1, 2, 3, 90, 2, "Idle", false), prop("p", "Tower", 0, 0, 0, 0, 1, "", true),
                prop("q", "mod:m/a", 0, 0, 0, 0, 99, "", true), remove_prop("p"), remove_prop("")];
            for i in 0..80 { prop("x" + i, "mod:m/a", 0, 0, 0, 0, 1, "", true); }
            this.full = prop("late", "mod:m/a", 0, 0, 0, 0, 1, "", true);
        }"#;
        let mut m = RhaiModule::new(src, "m").unwrap();
        let out = m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(out.effects, vec![([1.0, 2.5], "BlockBreak".to_owned(), 1.0)]);
        assert_eq!(out.props.len(), MAX_PROP_OPS);
        match &out.props[0] { PropOp::Set(p) => assert_eq!((p.owner.as_str(), p.id.as_str(), p.pos, p.rot, p.scale, p.anim.as_str(), p.visible), ("m", "p", [1.0, 2.0, 3.0], 90.0, 2.0, "Idle", false)), o => panic!("{o:?}") }
        assert_eq!(out.props[1], PropOp::Remove("p".into()));
        let st = m.state.clone().cast::<rhai::Map>();
        let codes = st["codes"].clone().into_array().unwrap().into_iter().map(|c| c.as_int().unwrap()).collect::<Vec<_>>();
        assert_eq!(codes, [0, 2, 0, 2, 2, 0, 2]);
        assert_eq!(st["full"].as_int().unwrap(), FULL as i64);
    }
    /// A presentation module's props are its own (the same id as a sim prop's is another prop), are capped together
    /// with the sim's 256, and a removal only removes its own.
    #[test] fn presentation_props_have_their_own_namespace_and_cap() {
        let set = |id: &str| PropOp::Set(crate::mod_runtime::ModProp { owner: "m".into(), id: id.into(), asset: "mod:m/a".into(), pos: [0.0; 3], rot: 0.0, scale: 1.0, anim: String::new(), visible: true });
        let mut props = Default::default();
        Layer::apply_props(&mut props, "a:s", vec![set("p"), set("p"), set("q")], 0);
        Layer::apply_props(&mut props, "b:s", vec![set("p")], 0);
        assert_eq!(props.len(), 3, "keyed by script and id");
        Layer::apply_props(&mut props, "a:s", vec![PropOp::Remove("p".into()), PropOp::Remove("zz".into())], 0);
        assert!(!props.contains_key(&("a:s".to_owned(), "p".to_owned())) && props.contains_key(&("b:s".to_owned(), "p".to_owned())));
        // 250 sim props leave room for 6 here in all; an existing one can still be moved.
        let mut props = Default::default();
        Layer::apply_props(&mut props, "a:s", (0..10).map(|i| set(&format!("p{i}"))).collect(), 250);
        assert_eq!(props.len(), 6);
        Layer::apply_props(&mut props, "a:s", vec![set("p0")], 250);
        assert_eq!(props.len(), 6);
    }
    /// A script's presentation file is Wasm if it starts with `\0asm`, else Rhai source; the layer runs it.
    #[test] fn layer_loads_either_kind() {
        assert!(matches!(Kind::load(b"fn on_frame(dt) { }", "m"), Ok(Kind::Rhai(_))));
        let wasm = module("", "", "", "");
        assert!(matches!(Kind::load(&wasm, "m"), Ok(Kind::Wasm(_))));
        assert!(Kind::load(&[0xff, 0xfe, 1], "m").is_err());
        assert!(Kind::load(b"fn on_frame(dt) { loop {", "m").is_err());
    }
    /// A loop is stopped by the frame's fuel (the layer then disables the module).
    #[test] fn frame_fuel_stops_a_loop() {
        let spin = module("", "", "(loop $l (br $l))", "");
        let (r, used) = Module::new(&spin, "m").unwrap().frame(frame(0.0), 16, FRAME_FUEL);
        assert!(r.is_err() && used <= FRAME_FUEL && used > FRAME_FUEL / 2, "{used}");
    }
    /// `on_frame` cost. `cargo test --profile game ... presentation_frame_cost -- --ignored --nocapture`
    /// (build tools/mod_examples/predict-walk first).
    #[test] #[ignore = "timing"] fn presentation_frame_cost() {
        let time = |m: &mut Module, keys: u128| {
            let published: Arc<[u8]> = Arc::from(&[0u8; 96][..]);
            let f = |i: u32| { let mut f = frame(1.0 / 60.0); (f.nums[FRAME_TIME], f.nums[FRAME_STEPS_PER_SECOND]) = (i as f64 / 60.0, 60.0); f.keys = keys; f.published = Some(published.clone()); f };
            for i in 0..1000 { m.frame(f(i), 16, FRAME_FUEL).0.unwrap(); }
            let t = std::time::Instant::now();
            let mut fuel = 0;
            for i in 1000..21_000 { fuel = m.frame(f(i), 16, FRAME_FUEL).1; }
            (t.elapsed().as_nanos() / 20_000, fuel)
        };
        let empty = wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "rtd6_present") (result i32) (i32.const 1024)) (func (export "on_frame") (param f64)))"#).unwrap();
        let (ns, fuel) = time(&mut Module::new(&empty, "m").unwrap(), 0);
        println!("empty on_frame: {ns} ns, {fuel} fuel");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/predict-walk/target/wasm32-unknown-unknown/release/predict_walk_present.wasm");
        let Ok(walk) = std::fs::read(path) else { println!("predict-walk not built; skipped"); return };
        let (ns, fuel) = time(&mut Module::new(&walk, "pw").unwrap(), 1 << 23);
        println!("predict-walk on_frame (nothing confirmed: the unconfirmed log at its cap): {ns} ns, {fuel} fuel");
    }
}

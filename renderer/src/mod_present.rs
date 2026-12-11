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
//!   data (`shader_*`, the same staging copies the sim writes) and screen text (`overlay_text`),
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
pub const IMPORTS: [&str; 23] = ["frame", "key_held", "published", "eye", "send", "recv", "shader_id", "shader_write", "shader_dirty", "shader_uniform", "overlay_text",
    // What reads the game without changing it (the sim's calls of these names, read only):
    "field", "entity_get", "status_get", "query", "query_rows", "helper",
    // What shows something without changing it: looks and floating text on entities, this machine's camera.
    "visual_show", "visual_hide", "float_text", "camera", "camera_reset", "pointer_lock"];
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
    pub visuals: Vec<crate::mod_visual::Op>, pub camera: Vec<CameraCall> }

struct Host {
    limits: StoreLimits,
    /// The mod (`<mod id>`) whose shader data it may write.
    owner: String,
    frame: Option<Frame>,
    out: FrameOut,
    /// Messages this frame may still send (the batch's room).
    room: usize,
    shader_bytes: usize,
    /// The sim module's `to_present` messages not read yet, oldest first (`recv`).
    inbox: std::collections::VecDeque<Vec<u8>>,
    /// The entity calls' bookkeeping (`mod_refs::Api`): fuel and the looks it queued.
    call: std::cell::RefCell<crate::mod_refs::Call>,
}

/// One loaded presentation module.
pub struct Module { store: Store<Host>, on_frame: TypedFunc<f64, ()>, #[allow(dead_code)] instance: wasmi::Instance }

/// Runs an entity read (or look) against the frame's game, then charges the guest the host work.
fn entity<R>(c: &mut Caller<'_, Host>, gone: R, f: impl FnOnce(&crate::mod_refs::Api) -> R) -> Result<R, wasmi::Error> {
    let game = c.data().frame.as_ref().and_then(|f| f.game);
    let (out, fuel) = match game {
        // (Set by `Layer::frame` from a reference that outlives the call, and cleared after it.)
        Some(GamePtr(p)) => { let api = crate::mod_refs::Api { g: unsafe { &*p }, call: &c.data().call }; let out = f(&api); (out, api.take_fuel()) }
        None => (gone, 0),
    };
    let left = c.get_fuel()?.checked_sub(fuel).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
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

impl Module {
    /// Loads a presentation module of mod `owner`. Refused: an import outside `IMPORTS` (named in
    /// the error), no `on_frame(f64)`, too large, or a start function past `START_FUEL`.
    pub fn new(wasm: &[u8], owner: &str) -> Result<Self, String> {
        if wasm.len() > MAX_BYTES { return Err("Presentation module is too large".into()); }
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
        let mut store = Store::new(&engine, Host { limits, owner: owner.to_owned(), frame: None, out: FrameOut::default(), room: 0, shader_bytes: 0, inbox: Default::default(), call: std::cell::RefCell::new(crate::mod_refs::Call::new(owner.into(), 2)) });
        store.limiter(|h| &mut h.limits);
        store.set_fuel(START_FUEL).map_err(|e| e.to_string())?;
        let mut linker = <Linker<Host>>::new(&engine);
        let e = |e: wasmi::errors::LinkerError| e.to_string();
        // A FRAME_* number of this frame (NaN outside `on_frame` or for an unknown field).
        linker.func_wrap("rtd6_present", "frame", |c: Caller<'_, Host>, field: u32| -> f64 {
            c.data().frame.as_ref().and_then(|f| f.nums.get(field as usize).copied()).unwrap_or(f64::NAN)
        }).map_err(e)?;
        // A key (mod key code) held on this machine now (while mods have the input).
        linker.func_wrap("rtd6_present", "key_held", |c: Caller<'_, Host>, code: u32| -> u32 {
            c.data().frame.as_ref().is_some_and(|f| code < 128 && f.keys >> code & 1 != 0) as u32
        }).map_err(e)?;
        // The last buffer the sim script published: its size (written if it fits), -1 none.
        linker.func_wrap("rtd6_present", "published", |mut c: Caller<'_, Host>, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
            let Some(b) = c.data().frame.as_ref().and_then(|f| f.published.clone()) else { return Ok(-1) };
            if b.len() <= cap as usize { write(&mut c, out, &b)?; }
            Ok(b.len() as i32)
        }).map_err(e)?;
        // This frame's mod-camera eye (look mode keeps the local look).
        linker.func_wrap("rtd6_present", "eye", |mut c: Caller<'_, Host>, x: f64, y: f64, z: f64| -> u32 {
            if ![x, y, z].iter().all(|v| v.is_finite()) { return INVALID; }
            c.data_mut().out.eye = Some([x, y, z]);
            OK
        }).map_err(e)?;
        // Bytes for the sim script's `on_message`, with this player's next input batch.
        linker.func_wrap("rtd6_present", "send", |mut c: Caller<'_, Host>, p: u32, n: u32| -> Result<u32, wasmi::Error> {
            if n as usize > ModMessage::MAX_BYTES { return Ok(INVALID); }
            let Some(b) = read(&c, p, n, ModMessage::MAX_BYTES) else { return Err(wasmi::Error::new("bad pointer")) };
            let h = c.data_mut();
            if h.room == 0 { h.out.dropped += 1; return Ok(FULL); }
            h.room -= 1;
            h.out.sent.push(b);
            Ok(OK)
        }).map_err(e)?;
        // The next message from the sim module (`to_present`, made in a step before this frame):
        // its size, written and taken off if it fits (else it stays); -1 none.
        linker.func_wrap("rtd6_present", "recv", |mut c: Caller<'_, Host>, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
            let Some(n) = c.data().inbox.front().map(Vec::len) else { return Ok(-1) };
            if n <= cap as usize {
                let m = c.data_mut().inbox.pop_front().unwrap_or_default();
                write(&mut c, out, &m)?;
            }
            Ok(n as i32)
        }).map_err(e)?;
        // The mod's shader data (`mod_shaders`; u32::MAX / 2 refused): only this module writes it
        // (the sim module has no shader calls), so the sim never waits on, or lags behind, a texture.
        linker.func_wrap("rtd6_present", "shader_id", |c: Caller<'_, Host>, p: u32, n: u32| -> u32 {
            let (Some(name), Some((decls, _, owner))) = (read(&c, p, n, 64).and_then(|b| String::from_utf8(b).ok()), shaders(&c)) else { return u32::MAX };
            crate::mod_shaders::id_of(&decls, &owner, &name)
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "shader_write", |mut c: Caller<'_, Host>, id: u32, offset: u32, p: u32, n: u32| -> u32 {
            let (Some(b), Some((decls, shared, owner))) = (read(&c, p, n, crate::mod_shaders::CALL_BYTES), shaders(&c)) else { return crate::mod_shaders::REFUSED };
            let mut used = c.data().shader_bytes;
            let r = crate::mod_shaders::write(&decls, &shared, &owner, id, offset, &b, &mut used);
            c.data_mut().shader_bytes = used;
            r
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "shader_dirty", |c: Caller<'_, Host>, id: u32, first: u32, count: u32| -> u32 {
            let Some((decls, shared, owner)) = shaders(&c) else { return crate::mod_shaders::REFUSED };
            crate::mod_shaders::dirty(&decls, &shared, &owner, id, first, count)
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "shader_uniform", |c: Caller<'_, Host>, id: u32, x: f64, y: f64, z: f64, w: f64| -> u32 {
            let Some((decls, shared, owner)) = shaders(&c) else { return crate::mod_shaders::REFUSED };
            crate::mod_shaders::uniform(&decls, &shared, &owner, id, [x as f32, y as f32, z as f32, w as f32])
        }).map_err(e)?;
        // Screen text this frame: (x, y) logical pixels, colour 0xRRGGBB, size in pixels.
        linker.func_wrap("rtd6_present", "overlay_text", |mut c: Caller<'_, Host>, x: f64, y: f64, p: u32, n: u32, rgb: u32, size: f64| -> u32 {
            let Some(text) = read(&c, p, n, TEXT_BYTES).and_then(|b| String::from_utf8(b).ok()) else { return INVALID };
            if ![x, y, size].iter().all(|v| v.is_finite()) || !(4.0..=200.0).contains(&size) || text.chars().any(char::is_control) { return INVALID; }
            let out = &mut c.data_mut().out;
            if out.texts.len() >= MAX_TEXTS { return FULL; }
            out.texts.push(Text { at: [x as f32, y as f32], text, rgb: [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8], size: size as f32 });
            OK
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
        // Looks on entities and floating text (`mod_visual`, `Api::show`...): they only queue; `Layer`
        // hands them to the game's look store after the frame. Results: 0 done, 1 gone, 2 invalid.
        linker.func_wrap("rtd6_present", "visual_show", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32| -> Result<u32, wasmi::Error> {
            let Some(spec) = read(&c, p, n, QUERY_BYTES).and_then(|b| crate::mod_wire::spec(&b).ok()) else { return Ok(INVALID) };
            entity(&mut c, crate::mod_refs::GONE, |a| a.show(r, spec))
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "visual_hide", |mut c: Caller<'_, Host>, r: i64| -> Result<u32, wasmi::Error> {
            entity(&mut c, crate::mod_refs::GONE, |a| a.hide(r))
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "float_text", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32, rgb: u32| -> Result<u32, wasmi::Error> {
            let Some(s) = read(&c, p, n, TEXT_BYTES).and_then(|b| String::from_utf8(b).ok()) else { return Ok(INVALID) };
            entity(&mut c, crate::mod_refs::GONE, |a| a.float_text(r, &s, [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]))
        }).map_err(e)?;
        // This machine's mod camera, as the sim's `camera` command (degrees; yaw / pitch NaN: keep
        // the current; `look` 1: mouse look) but at once and only here. `camera_reset` ends it,
        // `pointer_lock` grabs the pointer (Escape ends it).
        linker.func_wrap("rtd6_present", "camera", |mut c: Caller<'_, Host>, x: f64, y: f64, z: f64, yaw: f64, pitch: f64, fov: f64, look: u32| -> u32 {
            use crate::mod_camera as cam;
            let slot = c.data().frame.as_ref().map_or(0, |f| f.nums[FRAME_SLOT] as u8);
            let opt = |v: f64| (!v.is_nan()).then_some(v as f32);
            let r = cam::Request { eye: [x as f32, y as f32, z as f32], yaw: opt(yaw), pitch: opt(pitch), fov: fov as f32, near: cam::NEAR, far: cam::FAR,
                player: Some(slot), blend_ticks: 0, mode: if look != 0 { cam::Mode::Look } else { cam::Mode::Fixed },
                sensitivity: cam::SENSITIVITY, pitch_min: -cam::PITCH_LIMIT, pitch_max: cam::PITCH_LIMIT };
            if ![x, y, z, fov].iter().all(|v| v.is_finite()) || !r.valid() { return INVALID; }
            let out = &mut c.data_mut().out;
            if out.camera.len() >= MAX_CAMERA_CALLS { return FULL; }
            out.camera.push(CameraCall::Set(r));
            OK
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "camera_reset", |mut c: Caller<'_, Host>| -> u32 {
            let out = &mut c.data_mut().out;
            if out.camera.len() >= MAX_CAMERA_CALLS { return FULL; }
            out.camera.push(CameraCall::Reset);
            OK
        }).map_err(e)?;
        linker.func_wrap("rtd6_present", "pointer_lock", |mut c: Caller<'_, Host>, on: u32| -> u32 {
            let out = &mut c.data_mut().out;
            if out.camera.len() >= MAX_CAMERA_CALLS { return FULL; }
            out.camera.push(CameraCall::Lock(on != 0));
            OK
        }).map_err(e)?;
        let instance = linker.instantiate_and_start(&mut store, &module).map_err(|e| e.to_string())?;
        let on_frame = instance.get_typed_func::<f64, ()>(&store, "on_frame").map_err(|_| "Presentation module has no on_frame(f64) export".to_owned())?;
        Ok(Self { store, on_frame, instance })
    }
    /// Tests: the guest's memory.
    #[cfg(test)] fn memory(&self) -> Vec<u8> { self.instance.get_memory(&self.store, "memory").map(|m| m.data(&self.store).to_vec()).unwrap_or_default() }
    /// The sim module's messages made since the last frame, for `recv` (in order; at most `INBOX` kept).
    pub fn deliver(&mut self, messages: impl IntoIterator<Item = Vec<u8>>) {
        let inbox = &mut self.store.data_mut().inbox;
        inbox.extend(messages);
        while inbox.len() > INBOX { inbox.pop_front(); }
    }
    /// Runs `on_frame(dt)` with `frame` and at most `fuel`, `room` messages left in the batch.
    /// What it asked for, and the fuel it used.
    pub fn frame(&mut self, frame: Frame, room: usize, fuel: u64) -> (Result<FrameOut, String>, u64) {
        if let Err(e) = self.store.set_fuel(fuel) { return (Err(e.to_string()), 0); }
        let dt = frame.nums[FRAME_DT];
        let h = self.store.data_mut();
        (h.frame, h.out, h.room, h.shader_bytes) = (Some(frame), FrameOut::default(), room, 0);
        *h.call.borrow_mut() = crate::mod_refs::Call::new(h.owner.as_str().into(), 2);
        let run = self.on_frame.call(&mut self.store, dt);
        let used = fuel - self.store.get_fuel().unwrap_or(0);
        let h = self.store.data_mut();
        h.frame = None;
        h.out.visuals = std::mem::take(&mut h.call.borrow_mut().visuals);
        (run.map_err(|e| e.to_string()).map(|()| std::mem::take(&mut h.out)), used)
    }
}

struct Entry { id: String, module: Module, disabled: bool }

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
    /// This machine's mod camera and pointer lock as presentation modules set them. When it has a
    /// camera for the player's slot it replaces the sim modules' (`View::update`).
    pub camera: crate::mod_camera::Store,
}
/// What this frame's `on_frame`s asked for: the camera eye (the last script's wins), screen texts,
/// and looks / floating texts on entities (`Visuals::apply`).
#[derive(Default)]
pub struct Drawn { pub eye: Option<[f32; 3]>, pub texts: Vec<Text>, pub visuals: Vec<crate::mod_visual::Op> }

impl Layer {
    pub fn active(&self) -> bool { self.scripts.iter().any(|e| !e.disabled) }
    /// A new mod set (`Runtime::session`): fresh modules, an empty outbox.
    pub fn sync(&mut self, rt: &Runtime) {
        if rt.session == self.session { return; }
        *self = Layer { session: rt.session, ..Layer::default() };
        for (id, bytes) in &rt.frame_modules {
            match Module::new(bytes, crate::mod_status::mod_of(id)) {
                Ok(module) => self.scripts.push(Entry { id: id.clone(), module, disabled: false }),
                Err(e) => eprintln!("Mod script {id}: presentation module not loaded: {e}"),
            }
        }
    }
    /// The messages for this player's input batch being sent now (in `send` order).
    pub fn take_messages(&mut self) -> Vec<ModMessage> { std::mem::take(&mut self.outbox) }
    /// Takes the sim modules' messages made in the steps since the last frame (`to_present`) to
    /// each one's module: they are read by `recv` in the frame after the step that made them.
    pub fn pull(&mut self, rt: &mut Runtime) {
        for (id, m) in std::mem::take(&mut rt.to_present) {
            if let Some(e) = self.scripts.iter_mut().find(|e| e.id == id && !e.disabled) { e.module.deliver([m]); }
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
            let (out, _fuel) = e.module.frame(frame, room, FRAME_FUEL);
            let secs = t.elapsed().as_secs_f64();
            self.stats = (self.stats.0 + 1, self.stats.1 + secs, self.stats.2.max(secs));
            match out {
                Ok(o) => {
                    if let Some(v) = o.eye { drawn.eye = Some(v.map(|v| v as f32)); }
                    drawn.texts.extend(o.texts);
                    drawn.visuals.extend(o.visuals);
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
                Err(err) => { e.disabled = true; self.camera.retain(|_| false); eprintln!("Mod script {} presentation module disabled: {err}", e.id); }
            }
        }
        if std::env::var_os("RRBTD6_PRESENT_STATS").is_some() && self.stats.0 > 0 && self.stats.0 % 600 == 0 {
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
    /// Only the presentation API links: anything else is refused at load, by name.
    #[test] fn sim_imports_are_refused_at_load() {
        for import in [r#"(import "rtd6" "command" (func (param i32 i32) (result i32)))"#, r#"(import "rtd6_present" "entity_set" (func))"#,
            r#"(import "env" "abort" (func))"#, r#"(import "rtd6_present" "frame" (memory 1))"#] {
            let wasm = wat::parse_str(format!(r#"(module {import} (func (export "on_frame") (param f64)))"#)).unwrap();
            let err = Module::new(&wasm, "m").err().unwrap_or_else(|| panic!("{import} linked"));
            assert!(err.starts_with("Presentation module imports ") && err.contains("may import only rtd6_present.{frame"), "{err}");
        }
        let none = wat::parse_str(r#"(module (func (export "on_tick")))"#).unwrap();
        assert!(Module::new(&none, "m").err().unwrap().contains("on_frame"));
        // The sim refuses the presentation imports by name too.
        let wasm = wat::parse_str(r#"(module (import "rtd6_present" "send" (func (param i32 i32) (result i32))))"#).unwrap();
        assert!(crate::mod_wasm::Script::new(&wasm, 2).err().unwrap().contains("presentation module"));
    }
    /// `send`: 256 bytes at most, and the batch's room; past it, dropped and counted.
    #[test] fn send_caps() {
        let wasm = wat::parse_str(r#"(module
            (import "rtd6_present" "send" (func $send (param i32 i32) (result i32)))
            (import "rtd6_present" "eye" (func $eye (param f64 f64 f64) (result i32)))
            (memory (export "memory") 1)
            (func (export "on_frame") (param $dt f64) (local $i i32)
                (i32.store (i32.const 1000) (call $send (i32.const 0) (i32.const 257)))
                (drop (call $eye (local.get $dt) (f64.const 0) (f64.const 0)))
                (loop $l
                    (i32.store8 (i32.const 0) (local.get $i))
                    (drop (call $send (i32.const 0) (i32.const 256)))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $l (i32.lt_u (local.get $i) (i32.const 18))))))"#).unwrap();
        let mut m = Module::new(&wasm, "m").unwrap();
        let out = m.frame(frame(0.5), ModMessage::MAX_BATCH, FRAME_FUEL).0.unwrap();
        assert_eq!(out.eye, Some([0.5, 0.0, 0.0]));
        assert_eq!((out.sent.len(), out.dropped), (16, 2));
        assert!(out.sent.iter().enumerate().all(|(i, b)| b.len() == 256 && b[0] == i as u8), "in send order");
        // With 3 left in the batch (13 queued by an earlier frame), 3 go.
        let out = m.frame(frame(0.5), 3, FRAME_FUEL).0.unwrap();
        assert_eq!((out.sent.len(), out.dropped), (3, 15));
        // The wire refuses what the host never sends.
        let msg = |n: usize| ModMessage { to: "m:s".into(), bytes: vec![0; n] };
        assert!(ModMessage::batch_valid(&vec![msg(256); 16]));
        assert!(!ModMessage::batch_valid(&vec![msg(256); 17]));
        assert!(!ModMessage::batch_valid(&[msg(257)]));
        let json = serde_json::to_string(&msg(257)).unwrap();
        assert!(serde_json::from_str::<ModMessage>(&json).is_err(), "too long on the wire");
        assert_eq!(serde_json::from_str::<ModMessage>(&serde_json::to_string(&msg(256)).unwrap()).unwrap(), msg(256));
    }
    /// `recv`: the sim module's messages come in order, one a call; one too big for the buffer stays.
    #[test] fn recv_reads_the_sim_messages_in_order() {
        let wasm = wat::parse_str(r#"(module
            (import "rtd6_present" "recv" (func $recv (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "on_frame") (param f64)
                (i32.store (i32.const 100) (call $recv (i32.const 200) (i32.const 2)))
                (i32.store (i32.const 104) (call $recv (i32.const 300) (i32.const 16)))
                (i32.store (i32.const 108) (call $recv (i32.const 400) (i32.const 16)))
                (i32.store (i32.const 112) (call $recv (i32.const 500) (i32.const 16)))))"#).unwrap();
        let mut m = Module::new(&wasm, "m").unwrap();
        m.deliver([vec![1, 2, 3], vec![4], vec![5, 6]]);
        m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        let mem = m.store.data().inbox.len();
        assert_eq!(mem, 0, "all three taken (the first was too big for 2 bytes, then fit the 16)");
        let memory = m.memory();
        let word = |at: usize| i32::from_le_bytes(memory[at..at + 4].try_into().unwrap());
        assert_eq!((word(100), word(104), word(108), word(112)), (3, 3, 1, 2), "sizes: too big (stays), then it, then the next two");
        assert_eq!(&memory[300..303], [1, 2, 3]);
        assert_eq!(&memory[400..401], [4]);
    }
    /// Camera calls queue in order and are capped; a NaN is refused; reads find nothing without a game.
    #[test] fn camera_calls_and_reads() {
        let wasm = wat::parse_str(r#"(module
            (import "rtd6_present" "camera" (func $cam (param f64 f64 f64 f64 f64 f64 i32) (result i32)))
            (import "rtd6_present" "camera_reset" (func $reset (result i32)))
            (import "rtd6_present" "pointer_lock" (func $lock (param i32) (result i32)))
            (import "rtd6_present" "entity_get" (func $get (param i64 i32) (result f64)))
            (import "rtd6_present" "float_text" (func $text (param i64 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "hi")
            (func (export "on_frame") (param f64) (local $i i32)
                (i32.store (i32.const 100) (call $cam (f64.const 0) (f64.const 10) (f64.const 0) (f64.const nan) (f64.const -30) (f64.const 60) (i32.const 1)))
                (i32.store (i32.const 104) (call $cam (f64.const nan) (f64.const 0) (f64.const 0) (f64.const 0) (f64.const 0) (f64.const 60) (i32.const 0)))
                (drop (call $lock (i32.const 1)))
                (drop (call $reset))
                (f64.store (i32.const 120) (call $get (i64.const 1) (i32.const 12)))
                (i32.store (i32.const 108) (call $text (i64.const 1) (i32.const 0) (i32.const 2) (i32.const 16711680)))
                (loop $l
                    (i32.store (i32.const 112) (call $reset))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $l (i32.lt_u (local.get $i) (i32.const 20))))))"#).unwrap();
        let mut m = Module::new(&wasm, "m").unwrap();
        let out = m.frame(frame(0.0), 16, FRAME_FUEL).0.unwrap();
        assert_eq!(out.camera.len(), MAX_CAMERA_CALLS, "capped; the NaN one was refused");
        match (&out.camera[0], &out.camera[1], &out.camera[2]) {
            (CameraCall::Set(r), CameraCall::Lock(true), CameraCall::Reset) => {
                assert_eq!((r.eye, r.yaw, r.pitch, r.mode, r.blend_ticks), ([0.0, 10.0, 0.0], None, Some(-30.0), crate::mod_camera::Mode::Look, 0));
            }
            other => panic!("{other:?}"),
        }
        let memory = m.memory();
        let word = |at: usize| i32::from_le_bytes(memory[at..at + 4].try_into().unwrap());
        assert_eq!((word(100), word(104), word(108), word(112)), (0, 2, 1, FULL as i32), "ok, NaN refused, no game (gone), the 17th full");
        assert!(f64::from_le_bytes(memory[120..128].try_into().unwrap()).is_nan(), "no game: nothing to read");
        assert!(out.visuals.is_empty());
    }
    /// A loop is stopped by the frame's fuel (the layer then disables the module).
    #[test] fn frame_fuel_stops_a_loop() {
        let spin = wat::parse_str(r#"(module (func (export "on_frame") (param f64) (loop $l (br $l))))"#).unwrap();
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
        let empty = wat::parse_str(r#"(module (func (export "on_frame") (param f64)))"#).unwrap();
        let (ns, fuel) = time(&mut Module::new(&empty, "m").unwrap(), 0);
        println!("empty on_frame: {ns} ns, {fuel} fuel");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/predict-walk/target/wasm32-unknown-unknown/release/predict_walk_present.wasm");
        let Ok(walk) = std::fs::read(path) else { println!("predict-walk not built; skipped"); return };
        let (ns, fuel) = time(&mut Module::new(&walk, "pw").unwrap(), 1 << 23);
        println!("predict-walk on_frame (nothing confirmed: the unconfirmed log at its cap): {ns} ns, {fuel} fuel");
    }
}

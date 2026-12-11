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
    if bytes.is_empty() || bytes.len() % 4 != 0 { return refused; }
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
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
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
            // (Set by `Layer::frame` from a reference that outlives the call.)
            let _scope = game.map(|GamePtr(p)| crate::mod_runtime::GameScopeGuard::enter(unsafe { &*p }, &call));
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
            match Kind::load(bytes, crate::mod_status::mod_of(id)) {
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
    /// What the interface costs per rendered frame (research: `mod-presentation-layer.md`, "Interface
    /// cost"). Run: `cargo test --release -p btd6-game --bin btd6-game presentation_interface_cost -- --ignored --nocapture`.
    /// A is today's interface, one host call per item; B is the same work through memory the host fills
    /// before the frame and reads after it (a frame block in, an out buffer back), which is how the
    /// sim module's command buffer works. Same inputs and outputs in both; B's host side is real
    /// (the writes, the reads, decoding the messages, copying the shader range).
    #[test] #[ignore = "timing"] fn presentation_interface_cost() {
        let decl: crate::mod_shaders::Decl = serde_json::from_value(serde_json::json!({"owner": "m", "name": "M", "targets": {},
            "data": [{"name": "glow", "size": [8, 1]}], "uniforms": ["Glow"]})).unwrap();
        let decls = Arc::new(vec![decl]);
        let shared = crate::mod_shaders::staging(&decls);
        let published: Arc<[u8]> = Arc::from(&[7u8; 96][..]);
        let looped = |import: &str, n: u32, call: &str| format!(
            "(local.set $i (i32.const 0)) (loop $l{import} {call} (local.set $i (i32.add (local.get $i) (i32.const 1))) (br_if $l{import} (i32.lt_u (local.get $i) (i32.const {n}))))");
        // A: today. 33 host calls: 9 frame, 6 key_held, published, 8 send (32 bytes), 4 overlay_text, 2 shader_id,
        // shader_write (16 bytes), shader_dirty, shader_uniform.
        let a = wat::parse_str(format!(r#"(module
            (import "rtd6_present" "frame" (func $frame (param i32) (result f64)))
            (import "rtd6_present" "key_held" (func $key (param i32) (result i32)))
            (import "rtd6_present" "published" (func $pub (param i32 i32) (result i32)))
            (import "rtd6_present" "send" (func $send (param i32 i32) (result i32)))
            (import "rtd6_present" "overlay_text" (func $text (param f64 f64 i32 i32 i32 f64) (result i32)))
            (import "rtd6_present" "shader_id" (func $sid (param i32 i32) (result i32)))
            (import "rtd6_present" "shader_write" (func $swrite (param i32 i32 i32 i32) (result i32)))
            (import "rtd6_present" "shader_dirty" (func $sdirty (param i32 i32 i32) (result i32)))
            (import "rtd6_present" "shader_uniform" (func $suni (param i32 f64 f64 f64 f64) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 64) "hello") (data (i32.const 160) "glow") (data (i32.const 168) "Glow")
            (func (export "on_frame") (param f64) (local $i i32) (local $id i32)
                {} {} (drop (call $pub (i32.const 512) (i32.const 96))) {} {}
                (local.set $id (call $sid (i32.const 160) (i32.const 4)))
                (drop (call $swrite (local.get $id) (i32.const 0) (i32.const 128) (i32.const 16)))
                (drop (call $sdirty (local.get $id) (i32.const 0) (i32.const 4)))
                (drop (call $suni (call $sid (i32.const 168) (i32.const 4)) (f64.const 1) (f64.const 0) (f64.const 0) (f64.const 1)))))"#,
            looped("f", 9, "(drop (call $frame (local.get $i)))"), looped("k", 6, "(drop (call $key (local.get $i)))"),
            looped("s", 8, "(drop (call $send (i32.const 0) (i32.const 32)))"),
            looped("t", 4, "(drop (call $text (f64.const 8) (f64.const 8) (i32.const 64) (i32.const 5) (i32.const 16777215) (f64.const 16)))"))).unwrap();
        // B: nothing imported. The host writes the frame block at 1024 (9 f64, keys u128, published len + 96 bytes) and zeroes the
        // headers at 1216 (message count, message bytes, command bytes, shader dirty lo / hi, uniform mask); the guest reads
        // its inputs where they are and appends outputs to its own memory: messages (u32 length + bytes) at 2056, commands
        // (the overlay texts, 28 bytes each) at 3072, texels in place at 4096, uniforms at 4000.
        let b = wat::parse_str(format!(r#"(module
            (memory (export "memory") 1)
            (data (i32.const 64) "hello")
            (func (export "on_frame") (param f64) (local $i i32) (local $acc f64) (local $keys i64) (local $len i32) (local $at i32)
                {} (local.set $keys (i64.load (i32.const 1096)))
                {}
                (local.set $acc (f64.add (local.get $acc) (f64.convert_i32_u (i32.load (i32.const 1112)))))
                (local.set $len (i32.load (i32.const 1220)))
                {}
                (i32.store (i32.const 1220) (local.get $len)) (i32.store (i32.const 1216) (i32.const 8))
                (local.set $len (i32.load (i32.const 1224)))
                {}
                (i32.store (i32.const 1224) (local.get $len))
                (i32.store (i32.const 4096) (i32.const 1)) (i32.store (i32.const 4100) (i32.const 2)) (i32.store (i32.const 4104) (i32.const 3)) (i32.store (i32.const 4108) (i32.const 4))
                (i32.store (i32.const 1228) (i32.const 0)) (i32.store (i32.const 1232) (i32.const 4))
                (f32.store (i32.const 4000) (f32.const 1)) (f32.store (i32.const 4012) (f32.const 1)) (i32.store (i32.const 1236) (i32.const 1))
                (f64.store (i32.const 8) (local.get $acc))))"#,
            looped("f", 9, "(local.set $acc (f64.add (local.get $acc) (f64.load (i32.add (i32.const 1024) (i32.shl (local.get $i) (i32.const 3))))))"),
            looped("k", 6, "(local.set $acc (f64.add (local.get $acc) (f64.convert_i64_u (i64.and (i64.shr_u (local.get $keys) (i64.extend_i32_u (local.get $i))) (i64.const 1)))))"),
            looped("s", 8, "(i32.store (i32.add (i32.const 2056) (local.get $len)) (i32.const 32)) (memory.copy (i32.add (i32.const 2060) (local.get $len)) (i32.const 0) (i32.const 32)) (local.set $len (i32.add (local.get $len) (i32.const 36)))"),
            looped("t", 4, "(local.set $at (i32.add (i32.const 3072) (local.get $len))) (i32.store (local.get $at) (i32.const 7)) (f32.store offset=4 (local.get $at) (f32.const 8)) (f32.store offset=8 (local.get $at) (f32.const 8)) (i32.store offset=12 (local.get $at) (i32.const 16777215)) (f32.store offset=16 (local.get $at) (f32.const 16)) (i32.store offset=20 (local.get $at) (i32.const 5)) (memory.copy (i32.add (local.get $at) (i32.const 24)) (i32.const 64) (i32.const 4)) (local.set $len (i32.add (local.get $len) (i32.const 28)))"))).unwrap();
        const N: u32 = 20_000;
        let frame_of = |i: u32| { let mut f = frame(1.0 / 60.0); f.nums[FRAME_TIME] = i as f64 / 60.0; f.keys = 0b101010; f.published = Some(published.clone()); f.shaders = Some((decls.clone(), shared.clone())); f };

        let mut m = Module::new(&a, "m").unwrap();
        for i in 0..1000 { m.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        let t = std::time::Instant::now();
        let mut fuel_a = 0;
        let mut sent = 0;
        for i in 0..N { let (out, fuel) = m.frame(frame_of(i), 16, FRAME_FUEL); sent += out.unwrap().sent.len(); fuel_a = fuel; }
        let ns_a = t.elapsed().as_nanos() / N as u128;
        assert_eq!(sent, 8 * N as usize);

        // B's host side: what a real host does around the call.
        let mut m = Module::new(&b, "m").unwrap();
        let mem = m.instance.get_memory(&m.store, "memory").unwrap();
        let mut run = |m: &mut Module, i: u32| {
            let mut block = [0u8; 216];
            let nums = [1.0 / 60.0, i as f64 / 60.0, 0.0, 0.0, 0.0, 0.0, 60.0, 800.0, 600.0];
            for (k, v) in nums.iter().enumerate() { block[k * 8..k * 8 + 8].copy_from_slice(&v.to_le_bytes()); }
            block[72..80].copy_from_slice(&0b101010u64.to_le_bytes());
            block[88..92].copy_from_slice(&96u32.to_le_bytes());
            block[92..188].copy_from_slice(&published);
            mem.write(&mut m.store, 1024, &block).unwrap();
            let (r, fuel) = m.frame(frame_of(i), 16, FRAME_FUEL);
            r.unwrap();
            let data = mem.data(&m.store);
            let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize;
            let (count, bytes, cmds, lo, hi, mask) = (word(1216), word(1220), word(1224), word(1228), word(1232), word(1236));
            // the messages: u32 length + bytes
            let mut out: Vec<Vec<u8>> = Vec::with_capacity(count);
            let mut at = 2056;
            while at < 2056 + bytes { let n = word(at); out.push(data[at + 4..at + 4 + n].to_vec()); at += 4 + n; }
            let commands = data[3072..3072 + cmds].to_vec();
            if hi > lo { if let Ok(mut s) = shared.lock() { if let Some(t) = s.mods.get_mut("m").and_then(|m| m.tex.get_mut(0)) { t.bytes[lo * 4..hi * 4].copy_from_slice(&data[4096 + lo * 4..4096 + hi * 4]); } } }
            if mask != 0 { if let Ok(mut s) = shared.lock() { if let Some(m) = s.mods.get_mut("m") { for (k, u) in m.uniforms[0].iter_mut().enumerate() { *u = f32::from_le_bytes(data[4000 + k * 4..4004 + k * 4].try_into().unwrap()); } } } }
            (out.len(), commands.len(), fuel)
        };
        for i in 0..1000 { run(&mut m, i); }
        let t = std::time::Instant::now();
        let mut last = (0, 0, 0);
        for i in 0..N { last = run(&mut m, i); }
        let ns_b = t.elapsed().as_nanos() / N as u128;
        assert_eq!((last.0, last.1), (8, 112));
        // The floor (an empty on_frame through the same `frame` call), and B's guest alone (no host reads or writes).
        let empty = wat::parse_str(r#"(module (func (export "on_frame") (param f64)))"#).unwrap();
        let mut e = Module::new(&empty, "m").unwrap();
        let t = std::time::Instant::now();
        for i in 0..N { e.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        let ns_floor = t.elapsed().as_nanos() / N as u128;
        let t = std::time::Instant::now();
        for i in 0..N { mem.write(&mut m.store, 1216, &[0u8; 24]).unwrap(); m.frame(frame_of(i), 16, FRAME_FUEL).0.unwrap(); }
        let ns_b_guest = t.elapsed().as_nanos() / N as u128;
        println!("floor (empty on_frame, same entry): {ns_floor} ns; B's guest alone: {ns_b_guest} ns");
        println!("A, one host call per item (33 calls): {ns_a} ns a frame, {fuel_a} fuel");
        println!("B, frame block in, out buffer back (0 calls): {ns_b} ns a frame (host side included), {} fuel", last.2);
    }
    /// What each presentation import costs one call at a time, against a store of the same size done
    /// as plain guest code (no host call): ns a call and guest fuel a call, 200 calls per frame.
    /// `cargo test --release -p btd6-game --bin btd6-game presentation_call_cost -- --ignored --nocapture`.
    #[test] #[ignore = "timing"] fn presentation_call_cost() {
        let decl: crate::mod_shaders::Decl = serde_json::from_value(serde_json::json!({"owner": "m", "name": "M", "targets": {},
            "data": [{"name": "glow", "size": [8, 1]}], "uniforms": ["Glow"]})).unwrap();
        let decls = Arc::new(vec![decl]);
        let shared = crate::mod_shaders::staging(&decls);
        let published: Arc<[u8]> = Arc::from(&[7u8; 96][..]);
        // (name, the import, the call)
        let calls: [(&str, &str, &str); 12] = [
            ("frame(field)", r#"(import "rtd6_present" "frame" (func $c (param i32) (result f64)))"#, "(drop (call $c (i32.const 0)))"),
            ("key_held(code)", r#"(import "rtd6_present" "key_held" (func $c (param i32) (result i32)))"#, "(drop (call $c (i32.const 3)))"),
            ("published(96 bytes)", r#"(import "rtd6_present" "published" (func $c (param i32 i32) (result i32)))"#, "(drop (call $c (i32.const 512) (i32.const 96)))"),
            ("send(32 bytes)", r#"(import "rtd6_present" "send" (func $c (param i32 i32) (result i32)))"#, "(drop (call $c (i32.const 0) (i32.const 32)))"),
            ("eye(x, y, z)", r#"(import "rtd6_present" "eye" (func $c (param f64 f64 f64) (result i32)))"#, "(drop (call $c (f64.const 1) (f64.const 2) (f64.const 3)))"),
            ("camera(7 args)", r#"(import "rtd6_present" "camera" (func $c (param f64 f64 f64 f64 f64 f64 i32) (result i32)))"#, "(drop (call $c (f64.const 1) (f64.const 2) (f64.const 3) (f64.const 0) (f64.const 0) (f64.const 60) (i32.const 0)))"),
            ("overlay_text(5 bytes)", r#"(import "rtd6_present" "overlay_text" (func $c (param f64 f64 i32 i32 i32 f64) (result i32)))"#, "(drop (call $c (f64.const 8) (f64.const 8) (i32.const 64) (i32.const 5) (i32.const 16777215) (f64.const 16)))"),
            ("shader_id(name)", r#"(import "rtd6_present" "shader_id" (func $c (param i32 i32) (result i32)))"#, "(drop (call $c (i32.const 160) (i32.const 4)))"),
            ("shader_write(16 bytes)", r#"(import "rtd6_present" "shader_write" (func $c (param i32 i32 i32 i32) (result i32)))"#, "(drop (call $c (i32.const 0) (i32.const 0) (i32.const 128) (i32.const 16)))"),
            ("shader_dirty", r#"(import "rtd6_present" "shader_dirty" (func $c (param i32 i32 i32) (result i32)))"#, "(drop (call $c (i32.const 0) (i32.const 0) (i32.const 4)))"),
            ("shader_uniform", r#"(import "rtd6_present" "shader_uniform" (func $c (param i32 f64 f64 f64 f64) (result i32)))"#, "(drop (call $c (i32.const 16) (f64.const 1) (f64.const 0) (f64.const 0) (f64.const 1)))"),
            ("entity_get (no game)", r#"(import "rtd6_present" "entity_get" (func $c (param i64 i32) (result f64)))"#, "(drop (call $c (i64.const 1) (i32.const 12)))"),
        ];
        let frame_of = |i: u32| { let mut f = frame(1.0 / 60.0); f.nums[FRAME_TIME] = i as f64; f.published = Some(published.clone()); f.shaders = Some((decls.clone(), shared.clone())); f };
        const N: u32 = 4000;
        let body = |call: &str, n: u32| format!("(local.set $i (i32.const 0)) (loop $l {call} (local.set $i (i32.add (local.get $i) (i32.const 1))) (br_if $l (i32.lt_u (local.get $i) (i32.const {n}))))");
        let time = |wat: String| {
            let mut m = Module::new(&wat::parse_str(wat).unwrap(), "m").unwrap();
            let mut f = (0, 0);
            for i in 0..200 { m.frame(frame_of(i), 100_000, 50_000_000).0.unwrap(); }
            let t = std::time::Instant::now();
            for i in 0..N { f.1 = m.frame(frame_of(i), 100_000, 50_000_000).1; }
            ((t.elapsed().as_nanos() / N as u128) as f64, f.1 as f64)
        };
        let module = |import: &str, call: &str| format!(r#"(module {import} (memory (export "memory") 1) (data (i32.const 64) "hello") (data (i32.const 160) "glow")
            (func (export "on_frame") (param f64) (local $i i32) {}))"#, body(call, 200));
        let (floor_ns, floor_fuel) = time(module("", "(nop)"));
        println!("{:<24} {:>9} {:>10}   (per call, loop overhead removed; 0 fuel = not charged)", "import", "ns a call", "fuel a call");
        for (name, import, call) in calls {
            let (ns, fuel) = time(module(import, call));
            println!("{name:<24} {:>9.1} {:>10.1}", (ns - floor_ns) / 200.0, (fuel - floor_fuel) / 200.0);
        }
        // The same stores without a call: 4 stores = what a guest-side buffer costs for a small record.
        let (ns, fuel) = time(module("", "(i32.store (i32.const 2048) (i32.const 1)) (i32.store (i32.const 2052) (i32.const 2)) (i32.store (i32.const 2056) (i32.const 3)) (i32.store (i32.const 2060) (i32.const 4))"));
        println!("{:<24} {:>9.1} {:>10.1}", "4 plain i32 stores", (ns - floor_ns) / 200.0, (fuel - floor_fuel) / 200.0);
        let (ns, fuel) = time(module("", "(memory.copy (i32.const 2048) (i32.const 0) (i32.const 32))"));
        println!("{:<24} {:>9.1} {:>10.1}", "memory.copy 32 bytes", (ns - floor_ns) / 200.0, (fuel - floor_fuel) / 200.0);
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
                e.call_fn_with_options::<Dynamic>(rhai::CallFnOptions::new().eval_ast(false).rewind_scope(true).bind_this_ptr(&mut state), &mut scope, &ast, "on_frame", (i as f64 / 60.0,)).unwrap();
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
    /// A script's presentation file is Wasm if it starts with `\0asm`, else Rhai source; the layer runs it.
    #[test] fn layer_loads_either_kind() {
        assert!(matches!(Kind::load(b"fn on_frame(dt) { }", "m"), Ok(Kind::Rhai(_))));
        let wasm = wat::parse_str(r#"(module (func (export "on_frame") (param f64)))"#).unwrap();
        assert!(matches!(Kind::load(&wasm, "m"), Ok(Kind::Wasm(_))));
        assert!(Kind::load(&[0xff, 0xfe, 1], "m").is_err());
        assert!(Kind::load(b"fn on_frame(dt) { loop {", "m").is_err());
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

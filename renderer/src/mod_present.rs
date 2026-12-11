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
pub const IMPORTS: [&str; 11] = ["frame", "key_held", "published", "eye", "send", "recv", "shader_id", "shader_write", "shader_dirty", "shader_uniform", "overlay_text"];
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

/// One screen text (`overlay_text`): logical pixels from the window's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Text { pub at: [f32; 2], pub text: String, pub rgb: [u8; 3], pub size: f32 }

/// What `on_frame` reads this frame.
#[derive(Clone, Default)]
pub struct Frame {
    pub nums: [f64; FRAME_FIELDS], pub keys: u128, pub published: Option<Arc<[u8]>>,
    /// The match's shader declarations and staging copies (`mod_shaders`).
    pub shaders: Option<(Arc<Vec<crate::mod_shaders::Decl>>, crate::mod_shaders::Shared)>,
}
/// What `on_frame` asked for this frame. `sent`: its messages (each at most
/// `ModMessage::MAX_BYTES`); `dropped`: `send`s refused because the batch was full.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameOut { pub eye: Option<[f64; 3]>, pub texts: Vec<Text>, pub sent: Vec<Vec<u8>>, pub dropped: u32 }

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
}

/// One loaded presentation module.
pub struct Module { store: Store<Host>, on_frame: TypedFunc<f64, ()> }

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
        let mut store = Store::new(&engine, Host { limits, owner: owner.to_owned(), frame: None, out: FrameOut::default(), room: 0, shader_bytes: 0, inbox: Default::default() });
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
        let instance = linker.instantiate_and_start(&mut store, &module).map_err(|e| e.to_string())?;
        let on_frame = instance.get_typed_func::<f64, ()>(&store, "on_frame").map_err(|_| "Presentation module has no on_frame(f64) export".to_owned())?;
        Ok(Self { store, on_frame })
    }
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
        let run = self.on_frame.call(&mut self.store, dt);
        let used = fuel - self.store.get_fuel().unwrap_or(0);
        let h = self.store.data_mut();
        h.frame = None;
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
}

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
    /// Runs every `on_frame`: the camera eye one asked for (the last script's wins) and the texts.
    pub fn frame(&mut self, rt: &mut Runtime, shaders: Option<(Arc<Vec<crate::mod_shaders::Decl>>, crate::mod_shaders::Shared)>, input: &Input) -> (Option<[f32; 3]>, Vec<Text>) {
        let (mut eye, mut texts) = (None, Vec::new());
        let slot = input.slot.min(crate::mod_camera::SLOTS - 1);
        let [yaw, pitch] = input.look.map_or([f64::NAN; 2], |l| [l[0] as f64, l[1] as f64]);
        // The sim modules' messages made in the steps since the last frame, to each one's module.
        for (id, m) in std::mem::take(&mut rt.to_present) {
            if let Some(e) = self.scripts.iter_mut().find(|e| e.id == id && !e.disabled) { e.module.deliver([m]); }
        }
        for k in 0..self.scripts.len() {
            if self.scripts[k].disabled { continue; }
            let p = rt.published.get(&self.scripts[k].id);
            let frame = Frame {
                nums: [input.dt, input.now, yaw, pitch, slot as f64, p.map_or(f64::NAN, |p| p.tick as f64), input.sps, input.screen[0] as f64, input.screen[1] as f64],
                keys: input.keys,
                published: p.map(|p| p.bytes.clone()),
                shaders: shaders.clone(),
            };
            let room = ModMessage::MAX_BATCH.saturating_sub(self.outbox.len());
            let e = &mut self.scripts[k];
            let t = std::time::Instant::now();
            let (out, _fuel) = e.module.frame(frame, room, FRAME_FUEL);
            let secs = t.elapsed().as_secs_f64();
            self.stats = (self.stats.0 + 1, self.stats.1 + secs, self.stats.2.max(secs));
            match out {
                Ok(o) => {
                    if let Some(v) = o.eye { eye = Some(v.map(|v| v as f32)); }
                    texts.extend(o.texts);
                    self.dropped += o.dropped as u64;
                    self.outbox.extend(o.sent.into_iter().map(|bytes| ModMessage { to: e.id.clone(), bytes }));
                }
                // (A frame budget passed or a trap: only this module stops; the game goes on.)
                Err(err) => { e.disabled = true; eprintln!("Mod script {} presentation module disabled: {err}", e.id); }
            }
        }
        if std::env::var_os("RRBTD6_PRESENT_STATS").is_some() && self.stats.0 > 0 && self.stats.0 % 600 == 0 {
            eprintln!("present: {} calls, mean {:.1} us, worst {:.1} us, {} messages dropped", self.stats.0, self.stats.1 / self.stats.0 as f64 * 1e6, self.stats.2 * 1e6, self.dropped);
        }
        (eye, texts)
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
        for import in [r#"(import "rtd6" "command" (func (param i32 i32) (result i32)))"#, r#"(import "rtd6_present" "entity_get" (func))"#,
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

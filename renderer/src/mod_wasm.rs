//! WebAssembly mod scripts (`tools/modsdk-rs` is the guest side). Same hooks as the Rhai scripts:
//! each exported `fn()` is a hook of that name. Nothing is copied in: the guest asks for the numbers
//! it wants. `wasmi` interprets (no runtime code generation, so it also works on iOS); fuel limits
//! are counted, not timed, so co-op players stop a script at the same instruction. Floats are
//! deterministic too: wasmi's `deterministic` feature (the Wasm 3.0 deterministic profile) makes
//! every NaN an operation produces canonical, and NaNs the host hands in are canonical as well.
use wasmi::{Caller, Config, Engine, ExternType, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc};
use crate::mod_runtime::Decision;

pub const MAX_BYTES: usize = 1 << 20;
const MEMORY_BYTES: usize = 4 << 20;
const COMMAND_BYTES: usize = 256 << 10;
pub const CALL_FUEL: u64 = 1_000_000;

/// The presentation layer (`docs/dev/research/mod-presentation-layer.md`): what `publish` may hand
/// the script's presentation module at a time, one `to_present` message's size, and how many a hook may send.
pub const PUBLISH_BYTES: usize = 16 << 10;
pub const PRESENT_MESSAGE_BYTES: usize = 1024;
pub const PRESENT_MESSAGES_PER_CALL: usize = 16;
/// `to_present`'s result past that.
const PRESENT_FULL: u32 = 3;

/// What a running hook can read. `field` numbers are the ABI: `tools/modsdk-rs/src/lib.rs`.
pub trait View {
    fn num(&self, field: u32) -> f64;
    fn is_name(&self, name: &str) -> bool;
    fn has_tag(&self, tag: &str) -> bool;
    /// An event's text field (`mod_schema` `TEXT`), in the hooks that have it.
    fn text(&self, _field: u32) -> Option<String> { None }
    /// `on_message`: the bytes a player's presentation module sent (untrusted).
    fn message(&self) -> Option<Vec<u8>> { None }
    /// api_version 2's entity calls, for a script of that version.
    fn api(&self) -> Option<crate::mod_refs::Api<'_>> { None }
}

struct Host {
    view: Option<*const (dyn View + 'static)>,
    limits: StoreLimits,
    decision: Decision,
    /// What the call published (for the presentation module), and the messages it sent it.
    published: Option<Vec<u8>>,
    to_present: Vec<Vec<u8>>,
    /// The mod's id, for its `log` lines.
    owner: String,
}

pub struct Output {
    pub decision: Decision,
    /// The call's last `publish` (for the presentation module).
    pub published: Option<Vec<u8>>,
    /// The call's `to_present` messages, in order.
    pub to_present: Vec<Vec<u8>>,
    /// The bytes the hook left in its command buffer (`rtd6_commands`): encoded commands, in
    /// order, read into the engine's commands by `mod_wire::commands`.
    pub commands: Vec<u8>,
}

pub struct Script {
    store: Store<Host>, hooks: Vec<(String, TypedFunc<(), ()>)>, instance: wasmi::Instance, state_names: Vec<String>,
    /// Where the guest's command buffer header is (`rtd6_commands`): `ptr`, `len`, little-endian u32s.
    /// None: the module sends no commands (it doesn't export `rtd6_commands`).
    commands_at: Option<usize>,
    /// Where the guest's panic message header is (`rtd6_panic`), if it has one.
    panic_at: Option<usize>,
    /// The checksum's view of the memory, kept between checksums (`hash_state`).
    memory_hash: std::sync::Mutex<MemoryHash>,
}
// The only non-Send part is `Host::view`, which is Some only inside `call` (&mut self).
unsafe impl Send for Script {}
unsafe impl Sync for Script {}

/// The co-op checksum runs once per co-op frame (6 steps; back to back while a rejoin catches
/// up), and a Rust guest has about 1 MiB of memory. Hashing all of it each time cost about 0.3 ms
/// per script. Instead each 4 KiB chunk keeps its own hash and a copy of its bytes: a checksum
/// compares the memory with the copy (memcmp) and rehashes only the chunks that changed, and
/// skips even that when no hook has run since the last one. The result is a hash of the chunk
/// hashes, so it changes whenever any byte does, as a hash of the whole memory would.
#[derive(Default)]
struct MemoryHash { dirty: bool, copy: Vec<u8>, chunks: Vec<[u8; 32]>, digest: [u8; 32] }
const CHUNK: usize = 4096;
impl MemoryHash {
    fn update(&mut self, data: &[u8]) -> [u8; 32] {
        if !self.dirty && self.copy.len() == data.len() { return self.digest; }
        // (Memory only grows; a fresh copy starts from zeros, which a chunk then differs from.)
        if self.copy.len() != data.len() {
            self.copy.resize(data.len(), 0);
            let n = data.len().div_ceil(CHUNK);
            let zero = *blake3::hash(&[0; CHUNK]).as_bytes();
            self.chunks.resize(n, zero);
        }
        for (i, (now, was)) in data.chunks(CHUNK).zip(self.copy.chunks_mut(CHUNK)).enumerate() {
            if now != was {
                was.copy_from_slice(now);
                self.chunks[i] = *blake3::hash(now).as_bytes();
            }
        }
        let mut h = blake3::Hasher::new();
        h.update(&(data.len() as u64).to_le_bytes());
        for c in &self.chunks { h.update(c); }
        self.digest = *h.finalize().as_bytes();
        self.dirty = false;
        self.digest
    }
}

/// What the checksum cannot see is refused at load, so it never holds state: tables (which hold
/// function references with no bits to hash) can only change through `table.set / grow / fill /
/// copy / init` and `elem.drop`, so a module using them is refused, and its tables stay as the
/// module (checked by its SHA-256) made them; likewise a mutable global holding a reference. At
/// most 4096 globals, all hashed. (Rust guests use none of these.)
pub fn check(wasm: &[u8]) -> Result<(), String> {
    use wasmparser::{Operator, Parser, Payload, ValType};
    let e = |e: wasmparser::BinaryReaderError| e.to_string();
    for payload in Parser::new(0).parse_all(wasm) {
        match payload.map_err(e)? {
            Payload::GlobalSection(globals) => {
                if globals.count() > 4096 { return Err("More than 4096 globals".into()); }
                for g in globals {
                    let ty = g.map_err(e)?.ty;
                    if ty.mutable && matches!(ty.content_type, ValType::Ref(_)) { return Err("A mutable reference global".into()); }
                }
            }
            Payload::CodeSectionEntry(body) => {
                let mut ops = body.get_operators_reader().map_err(e)?;
                while !ops.eof() {
                    if let Operator::TableSet { .. } | Operator::TableGrow { .. } | Operator::TableFill { .. } | Operator::TableCopy { .. }
                        | Operator::TableInit { .. } | Operator::ElemDrop { .. } = ops.read().map_err(e)? {
                        return Err("Wasm scripts cannot change tables".into());
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The most local variables a module's functions may declare between them. A local costs the
/// loader time however few bytes declare it (`(local i64 x 30000)` is four bytes), so without a
/// cap a 1 MiB module of such functions held the game's loading for over a minute. The largest
/// example mod declares a few thousand.
pub const MAX_LOCALS: u64 = 1_000_000;

/// Refuses a module the loader would spend too long on, before it is compiled (`MAX_LOCALS`).
/// For the sim module and the presentation module alike.
pub fn check_cost(wasm: &[u8]) -> Result<(), String> {
    use wasmparser::{Parser, Payload};
    let e = |e: wasmparser::BinaryReaderError| e.to_string();
    let mut locals = 0u64;
    for payload in Parser::new(0).parse_all(wasm) {
        if let Payload::CodeSectionEntry(body) = payload.map_err(e)? {
            for group in body.get_locals_reader().map_err(e)? {
                locals += u64::from(group.map_err(e)?.0);
                if locals > MAX_LOCALS {
                    return Err(format!("Its functions declare more than {MAX_LOCALS} local variables in all"));
                }
            }
        }
    }
    Ok(())
}

const STATE: &str = "_rtd6.";
/// The module with its memory and every global also exported (as `_rtd6.*`), so `hash_state` can
/// read what the guest keeps. None if there is nothing to add or the bytes don't parse.
fn expose(wasm: &[u8]) -> Option<Vec<u8>> {
    fn leb(b: &mut &[u8]) -> Option<u32> {
        let mut v = 0u64;
        for shift in (0..35).step_by(7) {
            let (&x, rest) = b.split_first()?;
            *b = rest;
            v |= ((x & 0x7f) as u64) << shift;
            if x < 0x80 { return u32::try_from(v).ok(); }
        }
        None
    }
    fn put(mut v: u32, out: &mut Vec<u8>) {
        while v >= 0x80 { out.push(v as u8 | 0x80); v >>= 7; }
        out.push(v as u8);
    }
    let (mut rest, mut memories, mut globals) = (wasm.get(8..)?, 0, 0);
    while let Some((&id, mut tail)) = rest.split_first() {
        let start = wasm.len() - rest.len();
        let len = leb(&mut tail)? as usize;
        let (mut body, next) = tail.split_at_checked(len)?;
        match id {
            5 => memories = leb(&mut body)?.min(1),
            // (`check` refuses more than 4096.)
            6 => globals = leb(&mut body)?.min(4096),
            7 => {
                let count = leb(&mut body)?;
                let mut section = Vec::new();
                put(count.checked_add(memories + globals)?, &mut section);
                section.extend(body);
                // Export kinds: 2 memory, 3 global.
                for (kind, i) in (0..memories).map(|i| (2u8, i)).chain((0..globals).map(|i| (3, i))) {
                    let name = format!("{STATE}{kind}.{i}");
                    put(name.len() as u32, &mut section);
                    section.extend(name.as_bytes());
                    section.push(kind);
                    put(i, &mut section);
                }
                let mut out = wasm[..start].to_vec();
                out.push(7);
                put(section.len() as u32, &mut out);
                out.extend(section);
                out.extend(next);
                return Some(out);
            }
            _ => {}
        }
        rest = next;
    }
    None
}

/// A NaN from the host as the canonical one: the platforms' NaNs differ in sign and payload.
fn canonical(v: f64) -> f64 { if v.is_nan() { f64::NAN } else { v } }

/// Runs an entity call (api 2), then charges the guest for the host work it did.
fn entity<R>(c: &mut Caller<'_, Host>, gone: R, f: impl FnOnce(&crate::mod_refs::Api) -> R) -> Result<R, wasmi::Error> {
    let (out, fuel) = match view(c).and_then(|v| v.api()) {
        Some(api) => { let out = f(&api); (out, api.take_fuel()) }
        None => (gone, 0),
    };
    let left = c.get_fuel()?.checked_sub(fuel).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
    c.set_fuel(left)?;
    Ok(out)
}
fn write_out(c: &mut Caller<'_, Host>, ptr: u32, bytes: &[u8]) -> Result<(), wasmi::Error> {
    let m = c.get_export("memory").and_then(|m| m.into_memory()).ok_or_else(|| wasmi::Error::new("no memory"))?;
    m.write(c, ptr as usize, bytes).map_err(|_| wasmi::Error::new("bad pointer"))
}

/// A guest built with the SDK leaves its panic message in its own memory (`rtd6_panic` returns
/// the header: `ptr`, `len`, little-endian u32s; `abi.rs`, "Panics"). The address of that header.
pub(crate) fn panic_header<T>(instance: &wasmi::Instance, store: &mut Store<T>) -> Option<usize> {
    let f = instance.get_typed_func::<(), u32>(&*store, "rtd6_panic").ok()?;
    f.call(store, ()).ok().map(|at| at as usize)
}
/// The message a trapped guest left (untrusted: bounds checked, at most 256 bytes, made printable),
/// and its `len` set back to 0.
pub(crate) fn take_panic(data: &mut [u8], at: usize) -> Option<String> {
    let head = data.get_mut(at..at.checked_add(8)?)?;
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as usize;
    let (ptr, len) = (word(0), word(4).min(256));
    head[4..8].fill(0);
    if len == 0 { return None; }
    let text = String::from_utf8_lossy(data.get(ptr..ptr.checked_add(len)?)?);
    Some(text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect())
}
/// A failed call in words a mod author can act on: what stopped it, and what the guest said.
pub(crate) fn explain(e: &wasmi::Error, fuel: u64, said: Option<String>) -> String {
    use wasmi::TrapCode;
    match (e.as_trap_code(), said) {
        (Some(TrapCode::OutOfFuel), _) => format!("ran out of fuel ({fuel} for this call): a loop that doesn't end, or too much work in one hook"),
        (Some(TrapCode::UnreachableCodeReached), Some(said)) => format!("panicked: {said}"),
        (Some(TrapCode::UnreachableCodeReached), None) => "panicked (unreachable; build with the current rtd6-mod SDK to see the message)".into(),
        (_, Some(said)) => format!("{e} ({said})"),
        (_, None) => e.to_string(),
    }
}

fn view<'a>(c: &'a Caller<'_, Host>) -> Option<&'a dyn View> {
    // Set by `call` from a reference that outlives the guest call.
    c.data().view.map(|p| unsafe { &*p })
}
fn bytes(c: &Caller<'_, Host>, ptr: u32, len: u32) -> Option<Vec<u8>> {
    if len as usize > COMMAND_BYTES { return None; }
    let memory = c.get_export("memory")?.into_memory()?;
    memory.data(c).get(ptr as usize..(ptr as usize).checked_add(len as usize)?).map(<[u8]>::to_vec)
}
fn text(c: &Caller<'_, Host>, ptr: u32, len: u32) -> Option<String> {
    String::from_utf8(bytes(c, ptr, len)?).ok()
}

impl Script {
    pub fn new(wasm: &[u8], api: u32) -> Result<Self, String> {
        // (Rust / Wasm mods start at api_version 2; api 1 is Rhai's.)
        if api < 2 { return Err("Wasm scripts need api_version 2".into()); }
        if wasm.len() > MAX_BYTES { return Err("Wasm script is too large".into()); }
        check(wasm)?;
        check_cost(wasm)?;
        let mut config = Config::default();
        config.consume_fuel(true);
        // All at load: lazy translation would charge its fuel to whichever call came first.
        config.compilation_mode(wasmi::CompilationMode::Eager);
        let engine = Engine::new(&config);
        let exposed = expose(wasm);
        let module = Module::new(&engine, exposed.as_deref().unwrap_or(wasm)).map_err(|e| e.to_string())?;
        // (A presentation import is refused by name: the sim module never runs per frame.)
        if let Some(i) = module.imports().find(|i| i.module() == crate::mod_present::IMPORT_MODULE) {
            return Err(format!("Sim module imports {}.{}: presentation calls belong in the script's presentation module (manifest `present`)", i.module(), i.name()));
        }
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY_BYTES).table_elements(4096)
            .instances(1).memories(1).tables(1).build();
        let mut store = Store::new(&engine, Host { view: None, limits, decision: Decision::default(), published: None, to_present: Vec::new(), owner: String::new() });
        store.limiter(|h| &mut h.limits);
        store.set_fuel(CALL_FUEL).map_err(|e| e.to_string())?;
        let mut linker = <Linker<Host>>::new(&engine);
        let e = |e: wasmi::errors::LinkerError| e.to_string();
        linker.func_wrap("rtd6", "num", |c: Caller<'_, Host>, field: u32| canonical(view(&c).map_or(0.0, |v| v.num(field)))).map_err(e)?;
        {
            // The `num` id of a field name; `u32::MAX` (which reads 0) for an unknown one.
            linker.func_wrap("rtd6", "field", |c: Caller<'_, Host>, p: u32, n: u32| -> u32 {
                text(&c, p, n).and_then(|name| crate::mod_runtime::field_id(&name)).unwrap_or(u32::MAX)
            }).map_err(e)?;
            // Entities (`mod_refs`): a reference is an i64; statuses 0 ok, 1 gone, 2 invalid.
            // A field of a gone entity (or another kind's) reads NaN.
            linker.func_wrap("rtd6", "entity_get", |mut c: Caller<'_, Host>, r: i64, field: u32| -> Result<f64, wasmi::Error> {
                Ok(canonical(entity(&mut c, None, |a| a.get(r, field))?.unwrap_or(f64::NAN)))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "entity_set", |mut c: Caller<'_, Host>, r: i64, field: u32, value: f64, layer: i64| -> Result<u32, wasmi::Error> {
                entity(&mut c, crate::mod_refs::GONE, |a| if layer < 0 { crate::mod_refs::INVALID } else { a.set(r, field, value, layer as u64) })
            }).map_err(e)?;
            // The size of this mod's data on `r` (written if it fits), or -1 if `r` is gone.
            linker.func_wrap("rtd6", "data", |mut c: Caller<'_, Host>, r: i64, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
                let Some(data) = entity(&mut c, None, |a| a.data(r))? else { return Ok(-1) };
                if data.len() <= cap as usize { write_out(&mut c, out, &data)?; }
                Ok(data.len() as i32)
            }).map_err(e)?;
            linker.func_wrap("rtd6", "set_data", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32| -> Result<u32, wasmi::Error> {
                if n as usize > crate::mod_refs::DATA_BYTES { return Ok(crate::mod_refs::INVALID); }
                let Some(data) = bytes(&c, p, n) else { return Err(wasmi::Error::new("bad pointer")) };
                entity(&mut c, crate::mod_refs::GONE, |a| a.set_data(r, &data))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "timer", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32, ticks: i64| -> Result<u32, wasmi::Error> {
                let Some(name) = text(&c, p, n) else { return Ok(crate::mod_refs::INVALID) };
                entity(&mut c, crate::mod_refs::GONE, |a| a.timer(r, &name, ticks))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "damage", |mut c: Caller<'_, Host>, r: i64, amount: i64, p: u32, n: u32, credit: i64, layer: i64| -> Result<u32, wasmi::Error> {
                let Some(tag) = text(&c, p, n) else { return Ok(crate::mod_refs::INVALID) };
                entity(&mut c, crate::mod_refs::GONE, |a| if layer < 0 { crate::mod_refs::INVALID } else { a.damage(r, amount, &tag, credit, layer as u64) })
            }).map_err(e)?;
            // Statuses (stage D): `id` this mod's (or `mod:id` another's, to read). Apply / remove
            // return a status (3 immune, 4 full); `status_get` reads 0 stacks, 1 seconds left,
            // 2 the source tower, NaN if `r` is gone or hasn't it.
            linker.func_wrap("rtd6", "status_apply", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32, stacks: i64, secs: f64, source: i64| -> Result<u32, wasmi::Error> {
                let Some(id) = text(&c, p, n) else { return Ok(crate::mod_refs::INVALID) };
                entity(&mut c, crate::mod_refs::GONE, |a| a.apply(r, &id, stacks, secs, source))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "status_remove", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32| -> Result<u32, wasmi::Error> {
                let Some(id) = text(&c, p, n) else { return Ok(crate::mod_refs::INVALID) };
                entity(&mut c, crate::mod_refs::GONE, |a| a.remove(r, &id))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "status_get", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32, what: u32| -> Result<f64, wasmi::Error> {
                let Some(id) = text(&c, p, n) else { return Ok(f64::NAN) };
                let got = entity(&mut c, None, |a| a.status(r, &id))?;
                Ok(got.map_or(f64::NAN, |(stacks, secs, source)| match what { 0 => stacks as f64, 1 => secs, 2 => source as f64, _ => f64::NAN }))
            }).map_err(e)?;
            // Visuals (stage E, presentation only): `look` an encoded `Spec::Look` (`mod_wire::spec`).
            linker.func_wrap("rtd6", "visual_show", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32| -> Result<u32, wasmi::Error> {
                let Some(spec) = bytes(&c, p, n).and_then(|b| crate::mod_wire::spec(&b).ok()) else { return Ok(crate::mod_refs::INVALID) };
                entity(&mut c, crate::mod_refs::GONE, |a| a.show(r, spec))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "visual_hide", |mut c: Caller<'_, Host>, r: i64| -> Result<u32, wasmi::Error> {
                entity(&mut c, crate::mod_refs::GONE, |a| a.hide(r))
            }).map_err(e)?;
            linker.func_wrap("rtd6", "float_text", |mut c: Caller<'_, Host>, r: i64, p: u32, n: u32, rgb: u32| -> Result<u32, wasmi::Error> {
                let Some(s) = text(&c, p, n) else { return Ok(crate::mod_refs::INVALID) };
                entity(&mut c, crate::mod_refs::GONE, |a| a.float_text(r, &s, [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]))
            }).map_err(e)?;
            // (No shader data imports: it is written by the presentation module, `mod_present`.)
            // The presentation layer. `publish` hands the script's presentation module a buffer (the
            // latest per script wins; charged by size). `to_present` queues a message for it (at
            // most 16 a call; delivered after the step). `message`, in `on_message`: the bytes a
            // player's presentation module sent (size, written if it fits; -1 elsewhere): untrusted.
            linker.func_wrap("rtd6", "publish", |mut c: Caller<'_, Host>, p: u32, n: u32| -> Result<u32, wasmi::Error> {
                if n as usize > PUBLISH_BYTES { return Ok(crate::mod_refs::INVALID); }
                let Some(b) = bytes(&c, p, n) else { return Err(wasmi::Error::new("bad pointer")) };
                let left = c.get_fuel()?.checked_sub(b.len() as u64).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
                c.set_fuel(left)?;
                c.data_mut().published = Some(b);
                Ok(0)
            }).map_err(e)?;
            linker.func_wrap("rtd6", "to_present", |mut c: Caller<'_, Host>, p: u32, n: u32| -> Result<u32, wasmi::Error> {
                if n as usize > PRESENT_MESSAGE_BYTES { return Ok(crate::mod_refs::INVALID); }
                let Some(b) = bytes(&c, p, n) else { return Err(wasmi::Error::new("bad pointer")) };
                let left = c.get_fuel()?.checked_sub(b.len() as u64).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
                c.set_fuel(left)?;
                let h = c.data_mut();
                if h.to_present.len() >= PRESENT_MESSAGES_PER_CALL { return Ok(PRESENT_FULL); }
                h.to_present.push(b);
                Ok(0)
            }).map_err(e)?;
            linker.func_wrap("rtd6", "message", |mut c: Caller<'_, Host>, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
                let Some(b) = view(&c).and_then(|v| v.message()) else { return Ok(-1) };
                let left = c.get_fuel()?.checked_sub(b.len() as u64).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
                c.set_fuel(left)?;
                if b.len() <= cap as usize { write_out(&mut c, out, &b)?; }
                Ok(b.len() as i32)
            }).map_err(e)?;
            // `log`: a line for the mod's author (`mod_log`). Nothing reads it back, so it changes
            // nothing in the match; charged by size, refused over `mod_log::LOG_BYTES`.
            linker.func_wrap("rtd6", "log", |mut c: Caller<'_, Host>, p: u32, n: u32| -> Result<u32, wasmi::Error> {
                if n as usize > crate::mod_log::LOG_BYTES { return Ok(crate::mod_refs::INVALID); }
                let Some(b) = bytes(&c, p, n) else { return Err(wasmi::Error::new("bad pointer")) };
                let left = c.get_fuel()?.checked_sub(b.len() as u64).ok_or_else(|| wasmi::Error::new("out of fuel"))?;
                c.set_fuel(left)?;
                crate::mod_log::line(&c.data().owner, &String::from_utf8_lossy(&b));
                Ok(0)
            }).map_err(e)?;
            // Projectiles (`mod_spawn`): template `name` at (x, y), facing `dir` radians, credited
            // to a tower reference or 0; the projectile's reference, 0 if refused.
            linker.func_wrap("rtd6", "spawn_projectile", |mut c: Caller<'_, Host>, p: u32, n: u32, x: f64, y: f64, dir: f64, owner: i64| -> Result<i64, wasmi::Error> {
                let Some(name) = text(&c, p, n) else { return Ok(0) };
                entity(&mut c, 0, |a| a.spawn_projectile(&name, x, y, dir, owner))
            }).map_err(e)?;
            // An entity query's matches as rows: `spec` an encoded `Spec::Query` (`mod_wire::spec`),
            // `fields` `n` u32 field ids; writes whole rows (reference, fields...) as f64 and
            // returns how many matched, or -1 for a malformed spec.
            linker.func_wrap("rtd6", "query_rows", |mut c: Caller<'_, Host>, p: u32, n: u32, fp: u32, fnum: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
                let Some(spec) = bytes(&c, p, n).and_then(|b| crate::mod_wire::spec(&b).ok()).and_then(crate::mod_refs::QuerySpec::of) else { return Ok(-1) };
                let Some(fb) = bytes(&c, fp, fnum.min(17).saturating_mul(4)) else { return Err(wasmi::Error::new("bad pointer")) };
                let fields: Vec<u32> = fb.chunks_exact(4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect();
                let Some((rows, data)) = entity(&mut c, None, |a| a.query_rows(&spec, &fields, cap as usize))? else { return Ok(-1) };
                write_out(&mut c, out, &data)?;
                Ok(rows as i32)
            }).map_err(e)?;
            // An event's text field (`mod_schema` `TEXT`): its UTF-8 length (written only if it
            // fits in `cap`), -1 if the hook has none.
            linker.func_wrap("rtd6", "event_text", |mut c: Caller<'_, Host>, field: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
                let Some(t) = view(&c).and_then(|v| v.text(field)) else { return Ok(-1) };
                if t.len() <= cap as usize { write_out(&mut c, out, t.as_bytes())?; }
                Ok(t.len() as i32)
            }).map_err(e)?;
            // A read helper by number (`mod_helpers`): `n` f64 arguments; writes up to `cap`
            // outputs (f64) and returns how many it has, or -1 (unknown, bad argument, nothing).
            linker.func_wrap("rtd6", "helper", |mut c: Caller<'_, Host>, id: u32, ap: u32, n: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
                if n > 8 || id > u16::MAX as u32 { return Ok(-1); }
                let Some(ab) = bytes(&c, ap, n * 8) else { return Err(wasmi::Error::new("bad pointer")) };
                let args: Vec<f64> = ab.chunks_exact(8).map(|x| f64::from_le_bytes(x.try_into().unwrap())).collect();
                let mut o = [0.0; crate::mod_helpers::MAX_OUT];
                let Some(k) = entity(&mut c, None, |a| a.helper(id as u16, &args, &mut o))? else { return Ok(-1) };
                let fit: Vec<u8> = o[..k.min(cap as usize)].iter().flat_map(|v| v.to_le_bytes()).collect();
                write_out(&mut c, out, &fit)?;
                Ok(k as i32)
            }).map_err(e)?;
            // `spec` an encoded `Spec::Query` (`mod_wire::spec`); writes up to `cap` references (i64) and
            // returns how many matched, or -1 for a malformed spec.
            linker.func_wrap("rtd6", "query", |mut c: Caller<'_, Host>, p: u32, n: u32, out: u32, cap: u32| -> Result<i32, wasmi::Error> {
                let Some(spec) = bytes(&c, p, n).and_then(|b| crate::mod_wire::spec(&b).ok()).and_then(crate::mod_refs::QuerySpec::of) else { return Ok(-1) };
                let Some(refs) = entity(&mut c, None, |a| a.query_spec(&spec))? else { return Ok(-1) };
                let fit: Vec<u8> = refs.iter().take(cap as usize).flat_map(|r| r.to_le_bytes()).collect();
                write_out(&mut c, out, &fit)?;
                Ok(refs.len() as i32)
            }).map_err(e)?;
        }
        linker.func_wrap("rtd6", "is_name", |c: Caller<'_, Host>, p: u32, n: u32| -> u32 {
            text(&c, p, n).zip(view(&c)).is_some_and(|(s, v)| v.is_name(&s)) as u32
        }).map_err(e)?;
        linker.func_wrap("rtd6", "has_tag", |c: Caller<'_, Host>, p: u32, n: u32| -> u32 {
            text(&c, p, n).zip(view(&c)).is_some_and(|(s, v)| v.has_tag(&s)) as u32
        }).map_err(e)?;
        linker.func_wrap("rtd6", "decide", |mut c: Caller<'_, Host>, field: u32, value: f64| {
            let d = &mut c.data_mut().decision;
            match field {
                0 => d.cancel = value != 0.0,
                1 => d.unsubscribe = value != 0.0,
                2 => d.damage = Some(value),
                // Out-of-range counts become 0, which `Decision::validate` refuses.
                3 => d.count = Some(if value.fract() == 0.0 && (1.0..=256.0).contains(&value) { value as u32 } else { 0 }),
                4 => d.speed = Some(value as f32),
                5 => d.pierce = Some(value as f32),
                6 => d.direction = Some(value as f32),
                // `before_leak`'s lives.
                7 => d.lives = Some(value),
                // api 2 (versus): `before_fire`'s skip, and a bloon reference to aim at.
                8 => d.skip = value != 0.0,
                9 => d.target = Some(if value.fract() == 0.0 && value.abs() < 9e15 { value as i64 } else { 0 }),
                _ => d.damage = Some(f64::NAN),
            }
        }).map_err(e)?;
        // (A module built with an SDK from before the command buffer imports what is gone.)
        if let Some(old) = module.imports().find(|i| i.module() == "rtd6" && ["command", "command_bin", "call", "entity_rows", "get"].contains(&i.name())) {
            return Err(format!("This mod imports rtd6::{}, which is gone: rebuild it with the current rtd6-mod SDK", old.name()));
        }
        let instance = linker.instantiate_and_start(&mut store, &module).map_err(|e| e.to_string())?;
        let mut hooks = Vec::new();
        for export in module.exports() {
            if let ExternType::Func(f) = export.ty() {
                if f.params().is_empty() && f.results().is_empty() && !export.name().starts_with('_') {
                    let call = instance.get_typed_func::<(), ()>(&store, export.name()).map_err(|e| e.to_string())?;
                    hooks.push((export.name().to_owned(), call));
                }
            }
        }
        let state_names = module.exports().map(|e| e.name().to_owned()).filter(|n| n.starts_with(STATE)).collect();
        // The command buffer: the guest appends encoded commands to its own memory (no host call
        // per command); after each hook the host reads them and sets `len` back to 0.
        let commands_at = match instance.get_typed_func::<(), u32>(&store, "rtd6_commands") {
            Ok(f) => Some(f.call(&mut store, ()).map_err(|e| e.to_string())? as usize),
            Err(_) if instance.get_export(&store, "rtd6_commands").is_none() => None,
            Err(_) => return Err("rtd6_commands must be a function () -> i32".into()),
        };
        let panic_at = panic_header(&instance, &mut store);
        let mut s = Self { store, hooks, instance, state_names, commands_at, panic_at, memory_hash: Default::default() };
        s.take_commands().map_err(|e| format!("rtd6_commands: {e}"))?;
        Ok(s)
    }
    /// The guest's state between calls: its memory and globals (tables: see `check`).
    pub fn hash_state(&self, h: &mut blake3::Hasher) {
        for name in &self.state_names {
            match self.instance.get_export(&self.store, name) {
                Some(wasmi::Extern::Memory(m)) => {
                    let mut cache = self.memory_hash.lock().unwrap_or_else(|p| p.into_inner());
                    h.update(&cache.update(m.data(&self.store)));
                }
                Some(wasmi::Extern::Global(g)) => {
                    let bits = match g.get(&self.store) {
                        wasmi::Val::I32(v) => v as u32 as u64,
                        wasmi::Val::I64(v) => v as u64,
                        wasmi::Val::F32(v) => v.to_bits() as u64,
                        wasmi::Val::F64(v) => v.to_bits(),
                        // References have no bits to compare.
                        _ => 0,
                    };
                    h.update(&bits.to_le_bytes());
                }
                _ => {}
            }
        }
    }
    /// Names the mod its `log` lines are said for.
    pub fn owned_by(mut self, owner: &str) -> Self { self.store.data_mut().owner = owner.to_owned(); self }
    pub fn hooks(&self) -> impl Iterator<Item = &str> { self.hooks.iter().map(|h| h.0.as_str()) }
    /// Tests: an exported i32 global.
    #[cfg(test)] pub fn global_i32(&self, name: &str) -> Option<i32> { self.instance.get_global(&self.store, name)?.get(&self.store).i32() }
    /// Runs one hook with at most `fuel`. Returns what it said and the fuel it used.
    pub fn call(&mut self, name: &str, view: &dyn View, fuel: u64) -> (Result<Output, String>, u64) {
        let Some(hook) = self.hooks.iter().find(|h| h.0 == name).map(|h| h.1.clone()) else { return (Err(format!("No hook {name}")), 0) };
        if let Err(e) = self.store.set_fuel(fuel) { return (Err(e.to_string()), 0); }
        self.memory_hash.get_mut().unwrap_or_else(|p| p.into_inner()).dirty = true;
        // Erases the borrow's lifetime; cleared again before returning.
        let view: *const (dyn View + '_) = view;
        let view: *const (dyn View + 'static) = unsafe { std::mem::transmute(view) };
        let h = self.store.data_mut();
        (h.view, h.decision) = (Some(view), Decision::default());
        h.published = None;
        h.to_present.clear();
        // (Whatever an earlier hook left unread is dropped.)
        let _ = self.take_commands();
        let run = hook.call(&mut self.store, ());
        let used = fuel - self.store.get_fuel().unwrap_or(0);
        self.store.data_mut().view = None;
        // Read (and reset) even after a trap, so nothing carries into the next hook.
        let commands = self.take_commands();
        let said = run.as_ref().err().and(self.panic_at).and_then(|at| {
            let memory = self.instance.get_memory(&self.store, "memory")?;
            take_panic(memory.data_mut(&mut self.store), at)
        });
        let result = run.map_err(|e| explain(&e, fuel, said)).and_then(|()| {
            let h = self.store.data_mut();
            Ok(Output { decision: std::mem::take(&mut h.decision), published: h.published.take(), to_present: std::mem::take(&mut h.to_present), commands: commands? })
        });
        (result, used)
    }
    /// The bytes in the guest's command buffer (bounds checked, not read); sets its `len` to 0.
    fn take_commands(&mut self) -> Result<Vec<u8>, String> {
        let Some(at) = self.commands_at else { return Ok(Vec::new()) };
        let memory = self.instance.get_memory(&self.store, "memory").ok_or("No memory")?;
        let data = memory.data_mut(&mut self.store);
        let head = data.get_mut(at..at.wrapping_add(8)).ok_or("Command buffer header outside memory")?;
        let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as usize;
        let (ptr, len) = (word(0), word(4));
        head[4..8].fill(0);
        if len > COMMAND_BYTES { return Err("A callback's commands are at most 256 KiB".into()); }
        Ok(ptr.checked_add(len).and_then(|end| data.get(ptr..end)).ok_or("Command buffer outside memory")?.to_vec())
    }
}

/// Tests: what a WAT guest needs to send commands as the SDK does (`abi.rs`, "Commands").
#[cfg(test)]
pub(crate) mod test_guest {
    /// The command buffer (header at 60000, bytes from 60016) and `$send (ptr, len)`, which
    /// appends `len` encoded bytes from `ptr`. Goes after the module's one-page memory.
    pub const BUFFER: &str = r#"(func $send (param $p i32) (param $n i32) (local $at i32)
            (local.set $at (i32.load (i32.const 60004)))
            (memory.copy (i32.add (i32.const 60016) (local.get $at)) (local.get $p) (local.get $n))
            (i32.store (i32.const 60004) (i32.add (local.get $at) (local.get $n))))
        (func (export "rtd6_commands") (result i32) (i32.store (i32.const 60000) (i32.const 60016)) (i32.const 60000))"#;
    /// A value in the command encoding (`mod_wire`).
    #[allow(dead_code)] // test guest values: not every kind is built by a test yet
    #[derive(Clone)]
    pub enum V<'a> { I(i64), F(f64), B(bool), S(&'a str), L(Vec<V<'a>>), M(Vec<(&'a str, V<'a>)>) }
    /// The same value as Rhai's map gives it (a test running one spec through both).
    pub fn json(v: &V) -> serde_json::Value {
        match v {
            V::I(i) => (*i).into(), V::F(f) => (*f).into(), V::B(b) => (*b).into(), V::S(s) => (*s).into(),
            V::L(l) => l.iter().map(json).collect(), V::M(m) => m.iter().map(|(k, v)| (k.to_string(), json(v))).collect(),
        }
    }
    /// Spec `name` (`mod_commands::SPECS`: "query", "look") with `fields` by name, encoded with ids.
    pub fn spec<'a>(name: &'a str, fields: Vec<(&'a str, V<'a>)>) -> Vec<u8> {
        let c = crate::mod_commands::SPECS.iter().find(|c| c.op() == name).unwrap_or_else(|| panic!("no spec {name}"));
        let mut out = vec![8];
        out.extend(c.id.to_le_bytes());
        out.extend((fields.len() as u16).to_le_bytes());
        for (k, v) in &fields {
            let f = c.fields.iter().find(|f| f.name == *k).unwrap_or_else(|| panic!("{name}: no field {k}"));
            out.extend(f.id.to_le_bytes());
            put(v, &mut out);
        }
        out
    }
    fn put(v: &V, out: &mut Vec<u8>) {
        let text = |s: &str, out: &mut Vec<u8>| { out.extend((s.len() as u32).to_le_bytes()); out.extend(s.as_bytes()); };
        match v {
            V::I(i) => { out.push(3); out.extend(i.to_le_bytes()); }
            V::F(f) => { out.push(4); out.extend(f.to_le_bytes()); }
            V::B(b) => out.push(1 + *b as u8),
            V::S(s) => { out.push(5); text(s, out); }
            V::L(l) => { out.push(6); out.extend((l.len() as u32).to_le_bytes()); l.iter().for_each(|v| put(v, out)); }
            V::M(m) => { out.push(7); out.extend((m.len() as u32).to_le_bytes()); for (k, v) in m { text(k, out); put(v, out); } }
        }
    }
    /// Command `op` with `fields` (by name), encoded with their ids (`mod_commands`).
    pub fn cmd<'a>(op: &'a str, fields: Vec<(&'a str, V<'a>)>) -> Vec<u8> {
        let c = crate::mod_commands::COMMANDS.iter().find(|c| c.op() == op).unwrap_or_else(|| panic!("no command {op}"));
        let mut out = vec![8];
        out.extend(c.id.to_le_bytes());
        out.extend((fields.len() as u16).to_le_bytes());
        for (k, v) in &fields {
            let f = c.fields.iter().find(|f| f.name == *k).unwrap_or_else(|| panic!("{op}: no field {k}"));
            out.extend(f.id.to_le_bytes());
            put(v, &mut out);
        }
        out
    }
    /// `bytes` as a data segment at `at`.
    pub fn data(at: u32, bytes: &[u8]) -> String {
        let hex: String = bytes.iter().map(|b| format!("\\{b:02x}")).collect();
        format!(r#"(data (i32.const {at}) "{hex}")"#)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::test_guest::{cmd, data, V, BUFFER};
    struct Fake;
    impl View for Fake {
        fn num(&self, field: u32) -> f64 { field as f64 * 10.0 }
        fn is_name(&self, name: &str) -> bool { name == "Red" }
        fn has_tag(&self, tag: &str) -> bool { tag == "wet" }
    }
    fn guest() -> String {
        let clear = cmd("clear_bloons", vec![]);
        format!(r#"(module
        (import "rtd6" "num" (func $num (param i32) (result f64)))
        (import "rtd6" "has_tag" (func $tag (param i32 i32) (result i32)))
        (import "rtd6" "decide" (func $decide (param i32 f64)))
        (memory (export "memory") 1)
        {BUFFER}
        (data (i32.const 0) "wet")
        {clear_data}
        (global $n (mut f64) (f64.const 0))
        (func (export "before_damage")
            (global.set $n (f64.add (global.get $n) (f64.const 1)))
            (if (call $tag (i32.const 0) (i32.const 3))
                (then (call $decide (i32.const 2) (f64.add (call $num (i32.const 3)) (global.get $n))))))
        (func (export "on_round_end")
            (call $send (i32.const 16) (i32.const {n}))
            (call $send (i32.const 16) (i32.const {n})))
        (func (export "on_tick") (loop $l (br $l)))
        (func (export "_private")))"#, clear_data = data(16, &clear), n = clear.len())
    }
    fn script() -> Script { Script::new(&wat::parse_str(guest()).unwrap(), 2).unwrap() }
    #[test] fn hooks_read_on_demand_keep_state_and_return_decisions() {
        let mut s = script();
        let mut hooks: Vec<_> = s.hooks().collect();
        hooks.sort();
        assert_eq!(hooks, ["before_damage", "on_round_end", "on_tick"]);
        for n in [1.0, 2.0] {
            let (r, used) = s.call("before_damage", &Fake, CALL_FUEL);
            assert_eq!(r.unwrap().decision.damage, Some(30.0 + n));
            assert!(used > 0 && used < 1000);
        }
        let (r, _) = s.call("on_round_end", &Fake, CALL_FUEL);
        assert_eq!(r.unwrap().commands, [cmd("clear_bloons", vec![]), cmd("clear_bloons", vec![])].concat());
    }
    #[test] fn fuel_stops_loops_at_the_same_point() {
        let (a, used_a) = script().call("on_tick", &Fake, 5000);
        let (b, used_b) = script().call("on_tick", &Fake, 5000);
        assert!(a.is_err() && b.is_err());
        assert_eq!(used_a, used_b);
    }
    #[test] fn a_trap_says_what_went_wrong() {
        // Out of fuel reads as that, with the call's budget.
        let e = script().call("on_tick", &Fake, 5000).0.err().unwrap();
        assert!(e.contains("ran out of fuel (5000 for this call)"), "{e}");
        // A guest with the SDK's panic buffer (header at 200: ptr, len; message at 300).
        let guest = |len: u32, ptr: u32| wat::parse_str(format!(r#"(module (memory (export "memory") 1)
            (data (i32.const 300) "index out of bounds\n(src/lib.rs:41)")
            (func (export "rtd6_panic") (result i32) (i32.store (i32.const 200) (i32.const {ptr})) (i32.const 200))
            (func (export "on_pop") (i32.store (i32.const 204) (i32.const {len})) unreachable)
            (func (export "on_tick") (i32.store (i32.const 204) (i32.const {len}))))"#)).unwrap();
        let mut s = Script::new(&guest(35, 300), 2).unwrap();
        // (A message is read only after a trap.)
        s.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        let e = s.call("on_pop", &Fake, CALL_FUEL).0.err().unwrap();
        assert_eq!(e, "panicked: index out of bounds (src/lib.rs:41)", "control characters become spaces");
        // A lying header is no message, never a crash: outside memory, or absurdly long.
        for (len, ptr) in [(35, 70_000), (u32::MAX, 70_000), (35, u32::MAX)] {
            let e = Script::new(&guest(len, ptr), 2).unwrap().call("on_pop", &Fake, CALL_FUEL).0.err().unwrap();
            assert!(e.starts_with("panicked"), "{e}");
        }
        // Without the export: still clear that it panicked.
        let plain = wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "on_pop") unreachable))"#).unwrap();
        let e = Script::new(&plain, 2).unwrap().call("on_pop", &Fake, CALL_FUEL).0.err().unwrap();
        assert!(e.starts_with("panicked (unreachable"), "{e}");
    }
    #[test] fn unknown_imports_and_oversized_memory_are_refused() {
        for bad in [r#"(module (import "env" "open" (func)))"#, r#"(module (memory 100))"#] {
            assert!(Script::new(&wat::parse_str(bad).unwrap(), 2).is_err());
        }
    }
    /// `tools/modsdk-rs/src/abi.rs` (the guest ABI "header") and the host linker must list the same
    /// imports with the same types; every import is api 2's (Wasm has no api 1).
    #[test] fn abi_header_matches_host_imports() {
        const ABI: &str = include_str!("../../tools/modsdk-rs/src/abi.rs");
        const HOST: &str = include_str!("mod_wasm.rs");
        // (name, wasm params, wasm result, api_version) from abi.rs.
        let mut abi: Vec<(String, Vec<&str>, Option<&str>, u32)> = Vec::new();
        // (The `rtd6_present` block: the presentation module's imports, `mod_present`.)
        let mut present: Vec<(String, Vec<&str>, Option<&str>)> = Vec::new();
        let mut needs = 0;
        let mut block = "";
        for line in ABI.lines().map(str::trim) {
            if let Some(v) = line.strip_prefix("/// Needs api_version ") { needs = v.split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap(); continue; }
            if let Some(m) = line.strip_prefix("#[link(wasm_import_module = \"") { block = m.split('"').next().unwrap(); continue; }
            let Some(rest) = line.strip_prefix("#[link_name = \"") else { continue };
            let (name, rest) = rest.split_once("\"] ").unwrap_or_else(|| panic!("abi.rs: unparsable import line: {line}"));
            let (params, ret) = rest.split_once(" fn ").and_then(|(_, r)| r.split_once('(')).and_then(|(_, r)| r.split_once(')')).unwrap_or_else(|| panic!("abi.rs: no signature: {line}"));
            let wasm = |t: &str| match t.trim() {
                "u32" | "i32" | "usize" => "i32", "i64" => "i64", "f64" => "f64",
                t if t.starts_with("*const ") || t.starts_with("*mut ") => "i32",
                t => panic!("abi.rs: import `{name}` has unsupported type `{t}`"),
            };
            let params: Vec<&str> = params.split(',').filter(|p| !p.trim().is_empty())
                .map(|p| wasm(p.split_once(':').unwrap_or_else(|| panic!("abi.rs: `{name}` parameter without type")).1)).collect();
            let ret = ret.trim().trim_end_matches(';').trim().strip_prefix("->").map(wasm);
            if block == crate::mod_present::IMPORT_MODULE { present.push((name.to_string(), params, ret)); continue; }
            assert!(needs >= 1, "abi.rs: import `{name}` has no `/// Needs api_version N` line above it");
            abi.push((name.to_string(), params, ret, needs));
            needs = 0;
        }
        let host: Vec<&str> = HOST.split("linker.func_wrap(\"rtd6\", \"").skip(1).map(|r| r.split('"').next().unwrap()).collect();
        for n in &host { assert!(abi.iter().any(|a| a.0 == *n), "host registers rtd6.{n} but abi.rs does not declare it"); }
        for a in &abi { assert!(host.contains(&a.0.as_str()), "abi.rs declares rtd6.{} but the host does not register it", a.0); }
        let ty = |t: &str| t.to_string();
        for (name, params, ret, api) in &abi {
            let sig = format!("(param {}) {}", params.iter().map(|p| ty(p)).collect::<Vec<_>>().join(" "),
                ret.map_or(String::new(), |r| format!("(result {r})")));
            let sig = if params.is_empty() { sig.replace("(param ) ", "") } else { sig };
            let wat_src = format!("(module (import \"rtd6\" \"{name}\" (func {sig})) (memory (export \"memory\") 1))");
            let guest = wat::parse_str(&wat_src).unwrap();
            assert!(Script::new(&guest, 2).is_ok(), "rtd6.{name}: host linker rejects abi.rs signature {sig} at api 2");
            assert_eq!(*api, 2, "rtd6.{name}: abi.rs says api_version {api}; Wasm starts at 2");
            assert_eq!(Script::new(&guest, 1).err().as_deref(), Some("Wasm scripts need api_version 2"));
        }
        // The presentation linker: the same names as abi.rs's block and `mod_present::IMPORTS`.
        const PRESENT_HOST: &str = include_str!("mod_present.rs");
        let host: Vec<&str> = PRESENT_HOST.split("linker.func_wrap(\"rtd6_present\", \"").skip(1).map(|r| r.split('"').next().unwrap()).collect();
        let names: Vec<&str> = present.iter().map(|p| p.0.as_str()).collect();
        assert!(!names.is_empty(), "abi.rs: no rtd6_present block");
        assert_eq!(host, names, "abi.rs's rtd6_present block and mod_present.rs's linker differ");
        assert_eq!(crate::mod_present::IMPORTS.to_vec(), names, "mod_present::IMPORTS");
        for (name, params, ret) in &present {
            let sig = format!("(param {}) {}", params.join(" "), ret.map_or(String::new(), |r| format!("(result {r})")));
            let sig = if params.is_empty() { sig.replace("(param ) ", "") } else { sig };
            let guest = wat::parse_str(format!("(module (import \"rtd6_present\" \"{name}\" (func {sig})) (memory (export \"memory\") 1) (func (export \"rtd6_present\") (result i32) (i32.const 1024)) (func (export \"on_frame\") (param f64)))")).unwrap();
            assert!(crate::mod_present::Module::new(&guest, "m").is_ok(), "rtd6_present.{name}: host linker rejects abi.rs signature {sig}");
        }
        // The block: abi.rs's PB_* offsets, slot flags and command ops are the host's `mod_present::blk`.
        let consts: std::collections::BTreeMap<String, usize> = ABI.lines().map(str::trim).filter_map(|l| {
            let rest = l.strip_prefix("pub(crate) const ")?;
            let (name, rest) = rest.split_once(':')?;
            ["PB_", "FLAG_", "CMD_"].iter().any(|p| name.starts_with(p)).then(|| ())?;
            Some((name.to_owned(), rest.split_once('=')?.1.trim().trim_end_matches(';').parse().ok()?))
        }).collect();
        for (name, off) in crate::mod_present::blk::OFFSETS { assert_eq!(consts.get(&format!("PB_{name}")), Some(&off), "abi.rs PB_{name}"); }
        let blk = crate::mod_present::blk::BYTES;
        assert_eq!(consts.get("PB_BYTES"), Some(&blk));
        use crate::mod_present::blk as h;
        for (name, v) in [("FLAG_CAMERA", h::FLAG_CAMERA as usize), ("FLAG_LOOK", h::FLAG_LOOK as usize), ("FLAG_EYE", h::FLAG_EYE as usize), ("CMD_TEXT", h::CMD_TEXT as usize),
            ("CMD_SHOW", h::CMD_SHOW as usize), ("CMD_HIDE", h::CMD_HIDE as usize), ("CMD_FLOAT", h::CMD_FLOAT as usize), ("CMD_CAMERA_RESET", h::CMD_CAMERA_RESET as usize),
            ("CMD_POINTER_LOCK", h::CMD_POINTER_LOCK as usize), ("CMD_SPAWN_EFFECT", h::CMD_SPAWN_EFFECT as usize),
            ("CMD_PROP", h::CMD_PROP as usize), ("CMD_REMOVE_PROP", h::CMD_REMOVE_PROP as usize)] { assert_eq!(consts.get(name), Some(&v), "abi.rs {name}"); }
    }
    /// The presentation layer: `publish` and `to_present` hand bytes out of a hook; `message` reads
    /// `on_message`'s bytes (and -1 elsewhere); the presentation imports are not the sim's.
    #[test]
    fn log_says_a_line_and_changes_nothing() {
        let wasm = wat::parse_str(r#"(module
            (import "rtd6" "log" (func $log (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "round 3\0aover")
            (func (export "on_tick")
                (i32.store (i32.const 100) (call $log (i32.const 0) (i32.const 12)))
                (i32.store (i32.const 104) (call $log (i32.const 0) (i32.const 1025))))
            (func (export "on_round_end") (drop (call $log (i32.const 65530) (i32.const 100)))))"#).unwrap();
        let mut sim = Script::new(&wasm, 2).unwrap().owned_by("my-mod:main");
        crate::mod_log::take_seen();
        let (out, used) = sim.call("on_tick", &Fake, CALL_FUEL);
        let out = out.unwrap();
        assert_eq!(crate::mod_log::take_seen(), ["Mod log my-mod:main: round 3 over"]);
        assert!(out.commands.is_empty() && out.published.is_none() && out.to_present.is_empty() && out.decision == Decision::default());
        let m = sim.instance.get_memory(&sim.store, "memory").unwrap();
        let word = |s: &Script, at: usize| i32::from_le_bytes(m.data(&s.store)[at..at + 4].try_into().unwrap());
        assert_eq!((word(&sim, 100), word(&sim, 104)), (0, 2), "said, too long");
        assert!(used >= 12, "charged by size");
        assert!(sim.call("on_round_end", &Fake, CALL_FUEL).0.is_err(), "a pointer outside memory stops the script");
        assert!(crate::mod_log::take_seen().is_empty());
    }
    #[test] fn publish_and_message() {
        let wasm = wat::parse_str(r#"(module
            (import "rtd6" "publish" (func $publish (param i32 i32) (result i32)))
            (import "rtd6" "to_present" (func $to_present (param i32 i32) (result i32)))
            (import "rtd6" "message" (func $message (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "{\"op")
            (func (export "on_tick") (local $i i32)
                (i32.store (i32.const 100) (call $publish (i32.const 0) (i32.const 4)))
                (i32.store (i32.const 104) (call $message (i32.const 200) (i32.const 16)))
                (i32.store (i32.const 112) (call $to_present (i32.const 0) (i32.const 1025)))
                (loop $l
                    (i32.store (i32.const 116) (call $to_present (i32.const 0) (i32.add (local.get $i) (i32.const 1))))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $l (i32.lt_u (local.get $i) (i32.const 17)))))
            (func (export "on_message")
                (i32.store (i32.const 108) (call $message (i32.const 200) (i32.const 16)))))"#).unwrap();
        assert!(Script::new(&wasm, 1).is_err(), "api 2 only");
        let mut sim = Script::new(&wasm, 2).unwrap();
        let out = sim.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        assert_eq!(out.published.as_deref(), Some(&b"{\"op"[..]));
        assert_eq!(out.to_present.len(), 16, "at most 16 a call, in order");
        assert!(out.to_present.iter().enumerate().all(|(i, m)| m.len() == i + 1));
        let m = sim.instance.get_memory(&sim.store, "memory").unwrap();
        let word = |s: &Script, at: usize| i32::from_le_bytes(m.data(&s.store)[at..at + 4].try_into().unwrap());
        assert_eq!((word(&sim, 100), word(&sim, 104), word(&sim, 112), word(&sim, 116)), (0, -1, 2, 3), "published, no message, too long, full");
        assert!(sim.call("on_tick", &Fake, CALL_FUEL).0.unwrap().to_present.len() == 16, "a new call starts empty");
        struct Msg;
        impl View for Msg {
            fn num(&self, _: u32) -> f64 { 0.0 }
            fn is_name(&self, _: &str) -> bool { false }
            fn has_tag(&self, _: &str) -> bool { false }
            fn message(&self) -> Option<Vec<u8>> { Some(vec![7, 8, 9]) }
        }
        sim.call("on_message", &Msg, CALL_FUEL).0.unwrap();
        assert_eq!(word(&sim, 108), 3);
        assert_eq!(&m.data(&sim.store)[200..203], [7, 8, 9]);
        for import in ["frame", "key_held", "published", "send", "recv"] {
            let guest = wat::parse_str(format!(r#"(module (import "rtd6_present" "{import}" (func)))"#)).unwrap();
            assert!(Script::new(&guest, 2).is_err(), "rtd6_present.{import} is not a sim import");
        }
    }
    #[test] fn field_names_resolve_for_api_2_only() {
        let guest = wat::parse_str(r#"(module
            (import "rtd6" "field" (func $f (param i32 i32) (result i32)))
            (import "rtd6" "decide" (func $d (param i32 f64)))
            (memory (export "memory") 1)
            (data (i32.const 0) "bloon.hpnope")
            (func (export "before_damage") (call $d (i32.const 2) (f64.convert_i32_u (call $f (i32.const 0) (i32.const 8)))))
            (func (export "before_fire") (call $d (i32.const 2) (f64.convert_i32_u (call $f (i32.const 8) (i32.const 4))))))"#).unwrap();
        assert!(Script::new(&guest, 1).is_err());
        let mut s = Script::new(&guest, 2).unwrap();
        assert_eq!(s.call("before_damage", &Fake, CALL_FUEL).0.unwrap().decision.damage, Some(12.0));
        assert_eq!(s.call("before_fire", &Fake, CALL_FUEL).0.unwrap().decision.damage, Some(u32::MAX as f64));
    }
    #[test] fn wasm_entity_imports_are_api_2_only() {
        let guest = wat::parse_str(r#"(module
            (import "rtd6" "entity_get" (func $get (param i64 i32) (result f64)))
            (import "rtd6" "decide" (func $d (param i32 f64)))
            (func (export "before_damage") (call $d (i32.const 2) (call $get (i64.const 1) (i32.const 12)))))"#).unwrap();
        assert!(Script::new(&guest, 1).is_err());
        // Without a game (this fake view) every entity is gone: NaN, which `decide` refuses.
        let d = Script::new(&guest, 2).unwrap().call("before_damage", &Fake, CALL_FUEL).0.unwrap().decision;
        assert!(d.damage.is_some_and(|v| v.to_bits() == f64::NAN.to_bits()));
        // `spawn_projectile` too (the v1 ABI is unchanged).
        let spawn = wat::parse_str(r#"(module
            (import "rtd6" "spawn_projectile" (func $s (param i32 i32 f64 f64 f64 i64) (result i64)))
            (memory (export "memory") 1))"#).unwrap();
        assert!(Script::new(&spawn, 1).is_err());
        assert!(Script::new(&spawn, 2).is_ok());
    }
    #[test] fn private_globals_and_memory_are_hashed() {
        let hash = |s: &Script| { let mut h = blake3::Hasher::new(); s.hash_state(&mut h); h.finalize() };
        let guest = wat::parse_str(r#"(module (memory 1) (global $n (mut i32) (i32.const 0))
            (func (export "on_pop") (global.set $n (i32.add (global.get $n) (i32.const 1))))
            (func (export "on_tick") (i32.store8 (i32.const 9) (i32.const 1))))"#).unwrap();
        let mut s = Script::new(&guest, 2).unwrap();
        let mut seen = vec![hash(&s)];
        for hook in ["on_pop", "on_tick"] {
            s.call(hook, &Fake, CALL_FUEL).0.unwrap();
            assert!(!seen.contains(&hash(&s)), "{hook}");
            seen.push(hash(&s));
        }
    }
    /// The bits a NaN-making operation leaves in global 0 (an i64), for each operation.
    #[test] fn wasm_nans_are_canonical() {
        // ARM keeps a NaN operand's sign and payload (only quieting it), x86 too; the deterministic
        // profile gives the canonical NaN, 0x7FF8... / 0x7FC00000, either way. One of each kind of
        // operation, with a constant operand (folded at load) and without.
        let ops = [
            ("(f64.add (f64.reinterpret_i64 (global.get $in64)) (f64.const 1))", 0x7FF8_0000_0000_0000u64),
            ("(f64.add (f64.reinterpret_i64 (i64.const 0xFFF4000000000001)) (f64.const 1))", 0x7FF8_0000_0000_0000),
            ("(f64.promote_f32 (f32.reinterpret_i32 (global.get $in32)))", 0x7FF8_0000_0000_0000),
            ("(f64.min (f64.reinterpret_i64 (global.get $in64)) (f64.const 0))", 0x7FF8_0000_0000_0000),
            ("(f64.sqrt (f64.reinterpret_i64 (global.get $in64)))", 0x7FF8_0000_0000_0000),
            ("(f64.div (f64.const 0) (f64.const 0))", 0x7FF8_0000_0000_0000),
        ];
        for (op, want) in ops {
            let guest = format!(r#"(module (global $in64 (mut i64) (i64.const 0xFFF4000000000001)) (global $in32 (mut i32) (i32.const 0xFFA00001))
                (global $out (export "out") (mut i64) (i64.const 0))
                (func (export "on_tick") (global.set $out (i64.reinterpret_f64 {op}))))"#);
            let mut s = Script::new(&wat::parse_str(&guest).unwrap(), 2).unwrap();
            s.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
            let out = s.instance.get_global(&s.store, "out").unwrap().get(&s.store);
            assert_eq!(out.i64().unwrap() as u64, want, "{op}");
        }
        let guest = r#"(module (global $out (export "out") (mut i32) (i32.const 0))
            (func (export "on_tick") (global.set $out (i32.reinterpret_f32 (f32.demote_f64 (f64.reinterpret_i64 (i64.const 0xFFF4000000000001)))))))"#;
        let mut s = Script::new(&wat::parse_str(guest).unwrap(), 2).unwrap();
        s.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        assert_eq!(s.instance.get_global(&s.store, "out").unwrap().get(&s.store).i32().unwrap() as u32, 0x7FC0_0000);
        assert_eq!(canonical(f64::from_bits(0xFFF8_0000_0000_0001)).to_bits(), 0x7FF8_0000_0000_0000);
    }
    /// A module of `functions` empty functions that each declare `locals` i64 locals.
    fn locals_module(functions: u32, locals: u32) -> Vec<u8> {
        fn leb(mut v: u32, out: &mut Vec<u8>) { loop { let b = (v & 0x7f) as u8; v >>= 7; if v == 0 { out.push(b); break } out.push(b | 0x80); } }
        let mut w = b"\0asm\x01\0\0\0".to_vec();
        w.extend([1, 4, 1, 0x60, 0, 0]);
        let mut funcs = Vec::new();
        leb(functions, &mut funcs);
        funcs.extend(std::iter::repeat_n(0u8, functions as usize));
        w.push(3); leb(funcs.len() as u32, &mut w); w.extend(&funcs);
        let mut body = Vec::new();
        leb(locals, &mut body);
        let mut code = Vec::new();
        leb(functions, &mut code);
        for _ in 0..functions { code.push(body.len() as u8 + 3); code.push(1); code.extend(&body); code.extend([0x7e, 0x0b]); }
        w.push(10); leb(code.len() as u32, &mut w); w.extend(&code);
        w
    }
    #[test] fn a_module_that_would_stall_loading_is_refused_at_once() {
        // Under 1 MiB, yet 3.75 billion locals: loading it took over a minute before the cap.
        let bomb = locals_module(125_000, 30_000);
        assert!(bomb.len() <= MAX_BYTES);
        let started = std::time::Instant::now();
        let e = Script::new(&bomb, 2).err().expect("refused");
        assert!(e.contains("local variables"), "{e}");
        assert!(crate::mod_present::Module::new(&bomb, "m").err().expect("refused").contains("local variables"));
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "{:?}", started.elapsed());
        // At the cap it loads, and quickly.
        let most = locals_module(100, 10_000);
        assert!(check_cost(&most).is_ok());
        let started = std::time::Instant::now();
        Script::new(&most, 2).unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
        assert!(check_cost(&locals_module(101, 10_000)).is_err());
    }
    #[test] fn the_example_mods_are_far_under_the_load_caps() {
        let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/mod_examples");
        let mut seen = 0;
        for mod_dir in std::fs::read_dir(&examples).unwrap().flatten() {
            let Ok(scripts) = std::fs::read_dir(mod_dir.path().join("assets/scripts")) else { continue };
            for file in scripts.flatten().filter(|f| f.path().extension().is_some_and(|x| x == "wasm")) {
                let wasm = std::fs::read(file.path()).unwrap();
                let mut locals = 0u64;
                for payload in wasmparser::Parser::new(0).parse_all(&wasm) {
                    if let wasmparser::Payload::CodeSectionEntry(body) = payload.unwrap() {
                        for group in body.get_locals_reader().unwrap() { locals += u64::from(group.unwrap().0); }
                    }
                }
                assert!(locals * 20 < MAX_LOCALS, "{}: {locals} locals", file.path().display());
                assert!(check_cost(&wasm).is_ok());
                seen += 1;
            }
        }
        assert!(seen >= 5, "found {seen} example modules");
    }
    #[test] fn wasm_modules_that_change_tables_are_refused() {
        for bad in [
            r#"(module (table 1 funcref) (func (export "on_tick") (drop (table.grow 0 (ref.null func) (i32.const 1)))))"#,
            r#"(module (table 1 funcref) (func $f) (elem declare func $f) (func (export "on_tick") (table.set 0 (i32.const 0) (ref.func $f))))"#,
            r#"(module (global (mut funcref) (ref.null func)))"#,
        ] {
            assert!(Script::new(&wat::parse_str(bad).unwrap(), 2).is_err(), "{bad}");
        }
        // A fixed table for call_indirect, as Rust guests have, is fine.
        let ok = r#"(module (table 1 funcref) (func $f) (elem (i32.const 0) $f) (func (export "on_tick") (call_indirect (i32.const 0))))"#;
        Script::new(&wat::parse_str(ok).unwrap(), 2).unwrap();
    }
    #[test] fn wasm_memory_hash_follows_every_change() {
        let hash = |s: &Script| { let mut h = blake3::Hasher::new(); s.hash_state(&mut h); h.finalize() };
        let guest = wat::parse_str(r#"(module (memory 2) (global $v (mut i32) (i32.const 1))
            (func (export "on_tick") (i32.store8 (i32.const 70000) (global.get $v)) (global.set $v (i32.const 0)))
            (func (export "on_pop")))"#).unwrap();
        let mut s = Script::new(&guest, 2).unwrap();
        let mut fresh = Script::new(&guest, 2).unwrap();
        let start = hash(&s);
        s.call("on_pop", &Fake, CALL_FUEL).0.unwrap();
        assert_eq!(hash(&s), start, "no change");
        s.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        let one = hash(&s);
        assert_ne!(one, start);
        assert_eq!(hash(&s), one, "cached");
        // The global is 0 now: the byte goes back to 0, and so does the memory's part of the hash.
        s.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        fresh.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        fresh.call("on_tick", &Fake, CALL_FUEL).0.unwrap();
        assert_eq!(hash(&s), hash(&fresh), "the same state hashes the same, however it was reached");
    }
    /// The built tools/mod_examples/wasm-shield (`sh tools/mod_examples/build_all.sh wasm-shield`), or `RTD6_GUEST_WASM=<another guest>`.
    fn guest_wasm() -> Vec<u8> {
        let path = std::env::var("RTD6_GUEST_WASM").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/mod_examples/wasm-shield/target/wasm32-unknown-unknown/release/wasm_shield.wasm").into());
        std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e} (sh tools/mod_examples/build_all.sh wasm-shield)"))
    }
    /// `cargo test --profile game ... wasm_checksum_cost -- --ignored --nocapture`
    #[test] #[ignore = "timing; needs a built guest module"] fn wasm_checksum_cost() {
        let mut s = Script::new(&guest_wasm(), 2).unwrap();
        let pages = s.instance.get_memory(&s.store, "memory").map_or(0, |m| m.data(&s.store).len() / 65536);
        let full = |s: &Script| { let mut h = blake3::Hasher::new(); for n in &s.state_names { if let Some(wasmi::Extern::Memory(m)) = s.instance.get_export(&s.store, n) { h.update(m.data(&s.store)); } } h.finalize() };
        let time = |f: &mut dyn FnMut()| { let t = std::time::Instant::now(); for _ in 0..200 { f(); } t.elapsed().as_nanos() / 200 };
        let whole = time(&mut || { std::hint::black_box(full(&s)); });
        let idle = time(&mut || { let mut h = blake3::Hasher::new(); s.hash_state(&mut h); std::hint::black_box(h.finalize()); });
        let called = time(&mut || { s.call("before_damage", &Fake, CALL_FUEL).0.ok(); let mut h = blake3::Hasher::new(); s.hash_state(&mut h); std::hint::black_box(h.finalize()); });
        println!("{pages} pages: whole memory {whole} ns, cached {idle} ns, after a call {called} ns");
    }
    #[test] fn a_command_of_several_kib_goes_through() {
        // The host takes a command far longer than the SDK's old 256-byte buffer.
        let body = "x".repeat(3000);
        let popup = cmd("popup", vec![("title", V::S("t")), ("body", V::S(&body))]);
        let wat = format!(r#"(module
            (memory (export "memory") 1)
            {BUFFER}
            {d}
            (func (export "on_round_end") (call $send (i32.const 0) (i32.const {n}))))"#, d = data(0, &popup), n = popup.len());
        let mut s = Script::new(&wat::parse_str(wat).unwrap(), 2).unwrap();
        let out = s.call("on_round_end", &Fake, CALL_FUEL).0.unwrap().commands;
        assert_eq!(out, popup);
    }
    /// A module built before the command buffer is refused with a reason.
    #[test] fn an_old_command_import_says_rebuild() {
        let old = wat::parse_str(r#"(module (import "rtd6" "command" (func (param i32 i32) (result i32))) (memory (export "memory") 1))"#).unwrap();
        assert!(Script::new(&old, 2).err().unwrap().contains("rebuild it with the current rtd6-mod SDK"));
    }
    /// The buffer: read after the hook, `len` reset; a bad header or a truncated command fails
    /// the hook and leaves nothing for the next one.
    #[test] fn the_command_buffer_is_read_and_reset() {
        let end = cmd("end_match", vec![("winners", V::L(vec![V::F(0.0), V::F(1.0)]))]);
        let mut s = Script::new(&wat::parse_str(format!(r#"(module
            (memory (export "memory") 1)
            {BUFFER}
            {d}
            (func (export "on_round_end") (call $send (i32.const 0) (i32.const {n})))
            (func (export "on_tick") (call $send (i32.const 0) (i32.const 3)))
            (func (export "on_round_start") (i32.store (i32.const 60004) (i32.const 300000)))
            (func (export "on_new_game") (i32.store (i32.const 60000) (i32.const 70000)) (i32.store (i32.const 60004) (i32.const 1))))"#,
            d = data(0, &end), n = end.len())).unwrap(), 2).unwrap();
        for _ in 0..2 { assert_eq!(s.call("on_round_end", &Fake, CALL_FUEL).0.unwrap().commands, end, "read, then reset"); }
        // The runtime refuses what it can't read (`mod_wire`); the host only checks the bounds.
        assert_eq!(s.call("on_tick", &Fake, CALL_FUEL).0.unwrap().commands, end[..3]);
        assert_eq!(s.call("on_round_start", &Fake, CALL_FUEL).0.err().unwrap(), "A callback's commands are at most 256 KiB");
        assert_eq!(s.call("on_round_end", &Fake, CALL_FUEL).0.unwrap().commands, end, "nothing left over");
        // (`ptr` is the guest's: one pointing outside memory fails its hooks.)
        assert_eq!(s.call("on_new_game", &Fake, CALL_FUEL).0.err().unwrap(), "Command buffer outside memory");
    }
    /// `RTD6_GUEST_WASM=<built tools/mod_examples/wasm-shield> cargo test ... -- --ignored`
    #[test] #[ignore = "needs a built guest module"] fn sdk_example_runs() {
        let mut s = Script::new(&guest_wasm(), 2).unwrap();
        for left in (0..5).rev() {
            let d = s.call("before_damage", &Fake, CALL_FUEL).0.unwrap().decision;
            assert!(d.cancel);
            assert_eq!(d.unsubscribe, left == 0);
        }
        let out = s.call("on_round_end", &Fake, CALL_FUEL).0.unwrap().commands;
        assert_eq!(out, test_guest::cmd("cash", vec![("amount", test_guest::V::F(100.0))]));
    }
}

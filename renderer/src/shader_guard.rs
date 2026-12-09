//! Guards around mod shaders (docs/dev/research/mod-shaders.md 2.3, 2.4 and 5): the player's
//! permission, the global switch, Safe Mode, stall detection, the hang watchdog, toasts and the
//! stall dialog. Presentation only: nothing here reaches the simulation or a co-op peer; each
//! player's own settings decide what they draw.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Settings keys: `{mod id: files hash}` the player allowed; the global switch (true = all off);
/// Safe Mode and the mods it was entered for.
pub const ALLOWED: &str = "mod_shaders_allowed";
pub const ALL_OFF: &str = "mod_shaders_off";
pub const SAFE: &str = "mod_shaders_safe_mode";
pub const SAFE_MODS: &str = "mod_shaders_safe_mode_mods";
/// Written by the watchdog when the game stops responding with mod shaders drawing (beside the
/// settings, atomically), folded into the settings at the next launch.
pub const HANG_FILE: &str = "mod_shaders_safe_mode.json";
/// The relaunch flag: Safe Mode even if the settings could not be written.
pub const FLAG: &str = "--safe-mode-shaders";

/// `--safe-mode-shaders` on this run.
static FORCED_SAFE: AtomicBool = AtomicBool::new(false);
/// The stall dialog turned mod shaders off for the rest of this run.
static SESSION_OFF: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------------------------
// Permission (spec 5)
// ---------------------------------------------------------------------------------------------

/// The hash a permission is keyed by: every hook file of the mod (target, stage, path, bytes), so a
/// changed shader asks again. None if a file can't be read.
pub fn files_hash(folder: &Path, targets: &BTreeMap<String, crate::mod_shaders::Hooks>) -> Option<String> {
    let mut h = blake3::Hasher::new();
    for (t, hooks) in targets {
        for (stage, rel) in std::iter::once(("fragment", &hooks.fragment)).chain(hooks.vertex.as_ref().map(|v| ("vertex", v))) {
            let bytes = std::fs::read(folder.join("assets").join(rel)).ok()?;
            h.update(format!("{t}\0{stage}\0{rel}\0{}\0", bytes.len()).as_bytes());
            h.update(&bytes);
        }
    }
    Some(h.finalize().to_hex()[..32].to_owned())
}

pub fn allowed(settings: &Value, id: &str, hash: &str) -> bool { settings[ALLOWED][id].as_str() == Some(hash) }
pub fn all_off(settings: &Value) -> bool { settings[ALL_OFF].as_bool() == Some(true) }
pub fn safe_mode(settings: &Value) -> bool { FORCED_SAFE.load(Ordering::Relaxed) || settings[SAFE].as_bool() == Some(true) }
pub fn session_off() -> bool { SESSION_OFF.load(Ordering::Relaxed) }

/// Allows (Some(hash)) or withdraws (None) a mod's shaders.
pub fn set_allowed(root: &Path, id: &str, hash: Option<&str>) {
    let mut map = crate::read_settings(root)[ALLOWED].as_object().cloned().unwrap_or_default();
    match hash { Some(h) => { map.insert(id.into(), json!(h)); } None => { map.remove(id); } }
    crate::save_setting(root, ALLOWED, Value::Object(map));
}
pub fn set_all_off(root: &Path, off: bool) { crate::save_setting(root, ALL_OFF, json!(off)); }

/// Safe Mode on, for `mods` (names), whose permissions are withdrawn (`ids`): turning Safe Mode
/// off doesn't run them again until the player allows them again.
fn enter_safe_mode(root: &Path, names: &[String], ids: &[String]) {
    let mut map = crate::read_settings(root)[ALLOWED].as_object().cloned().unwrap_or_default();
    for id in ids { map.remove(id); }
    crate::save_setting(root, ALLOWED, Value::Object(map));
    crate::save_setting(root, SAFE_MODS, json!(names));
    crate::save_setting(root, SAFE, json!(true));
}
/// The Mods screen's "Turn mod shaders back on".
pub fn leave_safe_mode(root: &Path) {
    FORCED_SAFE.store(false, Ordering::Relaxed);
    SESSION_OFF.store(false, Ordering::Relaxed);
    crate::save_setting(root, SAFE, json!(false));
    crate::save_setting(root, SAFE_MODS, json!([]));
}

fn hang_path(root: &Path) -> PathBuf { crate::settings_path(root).with_file_name(HANG_FILE) }

/// At launch: the relaunch flag, and a watchdog report from a run that stopped responding (Safe
/// Mode, its mods' permissions withdrawn, and the dialog saying so on the home screen).
pub fn startup(root: &Path) {
    if std::env::args().any(|a| a == FLAG) {
        FORCED_SAFE.store(true, Ordering::Relaxed);
        crate::save_setting(root, SAFE, json!(true));
    }
    let path = hang_path(root);
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let report: Value = serde_json::from_str(&text).unwrap_or_default();
    let names: Vec<String> = report["mods"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    let ids: Vec<String> = report["ids"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
    enter_safe_mode(root, &names, &ids);
    let _ = std::fs::remove_file(&path);
    open(Dialog::AfterHang { mods: names });
}

// ---------------------------------------------------------------------------------------------
// Stall detection (spec 2.4)
// ---------------------------------------------------------------------------------------------

/// A frame is stalled when it took over this...
pub const STALL_SECS: f64 = 0.2;
/// ...this many in a row open the dialog...
pub const STALL_FRAMES: u32 = 15;
/// ...not counting the first frames after a match load (driver compiles).
pub const WARMUP_FRAMES: u32 = 60;

/// One rendered frame as the loop measured it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    /// The whole frame, start to start (seconds).
    pub total: f64,
    /// The wait in `next_frame` (the swap blocks while the GPU is behind).
    pub wait: f64,
    /// A mod override drew in it.
    pub drew: bool,
    /// Minimized or unfocused.
    pub background: bool,
}

#[derive(Default, Debug)]
pub struct Detector { run: u32, secs: f64, since_load: u32 }
impl Detector {
    pub fn match_loaded(&mut self) { *self = Self::default(); }
    /// Counts a frame; Some((frames, seconds)) when the run of stalled frames reaches
    /// STALL_FRAMES (then it starts over).
    pub fn frame(&mut self, f: Frame) -> Option<(u32, f64)> {
        self.since_load = self.since_load.saturating_add(1);
        let stalled = f.drew && !f.background && self.since_load > WARMUP_FRAMES && f.total > STALL_SECS && f.wait > f.total / 2.0;
        if !stalled { self.run = 0; self.secs = 0.0; return None; }
        self.run += 1;
        self.secs += f.total;
        if self.run < STALL_FRAMES { return None; }
        let out = (self.run, self.secs);
        self.run = 0;
        self.secs = 0.0;
        Some(out)
    }
}

// ---------------------------------------------------------------------------------------------
// The watchdog (a GPU that never returns: the main thread is stuck in the driver)
// ---------------------------------------------------------------------------------------------

pub const HANG_SECS: f64 = 3.0;

/// The watchdog's decision for one look: write the report, take it back, or nothing.
#[derive(Debug, PartialEq)]
pub enum Watch { Write, Withdraw, Nothing }
/// `gap`: seconds since the last heartbeat; `active`: overrides were drawing at it; `written`:
/// a report is on disk.
pub fn watch(gap: f64, active: bool, written: bool) -> Watch {
    if !written && active && gap > HANG_SECS { Watch::Write }
    else if written && gap < HANG_SECS { Watch::Withdraw } // (it recovered: a window drag, a debugger)
    else { Watch::Nothing }
}

struct Beat { at: AtomicU64, active: AtomicBool, mods: Mutex<(Vec<String>, Vec<String>)> }
static BEAT: Mutex<Option<Arc<Beat>>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u64 {
    static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

/// The report file, written atomically.
pub fn write_report(path: &Path, names: &[String], ids: &[String]) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json!({"mods": names, "ids": ids}).to_string())?;
    std::fs::rename(&tmp, path)
}

/// A frame with no mod override (menus, loading, `pace`): keeps the watchdog quiet.
pub fn beat_idle() {
    if !STARTED.load(Ordering::Relaxed) { return; } // (no mod shader ever drew: no lock, nothing)
    if let Some(b) = BEAT.lock().ok().and_then(|s| s.clone()) {
        b.active.store(false, Ordering::Relaxed);
        b.at.store(now_ms(), Ordering::Relaxed);
    }
}

/// Every frame: the heartbeat, with whether a mod override drew and whose (names, ids). The
/// thread starts with the first frame an override draws; without mods none ever runs.
pub fn heartbeat(root: &Path, active: bool, names: &[String], ids: &[String]) {
    let Ok(mut slot) = BEAT.lock() else { return };
    if slot.is_none() {
        if !active { return; }
        let beat = Arc::new(Beat { at: AtomicU64::new(now_ms()), active: AtomicBool::new(false), mods: Mutex::new((Vec::new(), Vec::new())) });
        let (b, path) = (beat.clone(), hang_path(root));
        let _ = std::thread::Builder::new().name("shader-watchdog".into()).spawn(move || {
            let mut written = false;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let gap = now_ms().saturating_sub(b.at.load(Ordering::Relaxed)) as f64 / 1000.0;
                match watch(gap, b.active.load(Ordering::Relaxed), written) {
                    Watch::Write => {
                        let (n, i) = b.mods.lock().map(|m| m.clone()).unwrap_or_default();
                        eprintln!("Mod shaders: no frame for {gap:.1} s while {} drew; Safe Mode file written", n.join(", "));
                        written = write_report(&path, &n, &i).is_ok();
                    }
                    Watch::Withdraw => { let _ = std::fs::remove_file(&path); written = false; }
                    Watch::Nothing => {}
                }
            }
        });
        *slot = Some(beat);
        STARTED.store(true, Ordering::Relaxed);
    }
    let b = slot.as_ref().unwrap();
    if active { if let Ok(mut m) = b.mods.lock() { if m.0 != names { *m = (names.to_vec(), ids.to_vec()); } } }
    b.active.store(active, Ordering::Relaxed);
    b.at.store(now_ms(), Ordering::Relaxed);
}

// ---------------------------------------------------------------------------------------------
// Toasts and the dialog
// ---------------------------------------------------------------------------------------------

static TOASTS: Mutex<Vec<(String, std::time::Instant)>> = Mutex::new(Vec::new());
pub const TOAST_SECS: f32 = 6.0;

pub fn toast(text: String) {
    eprintln!("{text}");
    if let Ok(mut t) = TOASTS.lock() { t.push((text, std::time::Instant::now())); }
}
/// The toasts showing now, oldest first, with their opacity (fading over the last second).
pub fn toasts() -> Vec<(String, f32)> {
    let Ok(mut t) = TOASTS.lock() else { return Vec::new() };
    t.retain(|(_, at)| at.elapsed().as_secs_f32() < TOAST_SECS);
    t.iter().rev().take(3).rev().map(|(s, at)| (s.clone(), (TOAST_SECS - at.elapsed().as_secs_f32()).clamp(0.0, 1.0))).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    /// In a match: drawing stalled (frames, seconds) while these mods' shaders drew.
    Stall { mods: Vec<(String, String, String)>, frames: u32, secs: f64 },
    /// At launch, after a run that stopped responding.
    AfterHang { mods: Vec<String> },
}
static DIALOG: Mutex<Option<Dialog>> = Mutex::new(None);
/// Shown already by the HUD (`take_new`).
static DIALOG_NEW: AtomicBool = AtomicBool::new(false);

fn open(d: Dialog) {
    if let Ok(mut s) = DIALOG.lock() { *s = Some(d); DIALOG_NEW.store(true, Ordering::Relaxed); }
}
pub fn dialog_open() -> bool { DIALOG.lock().is_ok_and(|d| d.is_some()) }
/// A dialog opened since the last call: (title, body, confirm, cancel).
pub fn take_new() -> Option<(String, String, String, Option<String>)> {
    if !DIALOG_NEW.swap(false, Ordering::Relaxed) { return None; }
    DIALOG.lock().ok()?.as_ref().map(words)
}

fn and_list(v: &[String]) -> String {
    match v { [] => "a mod".into(), [a] => a.clone(), [a @ .., b] => format!("{} and {b}", a.join(", ")) }
}
pub fn words(d: &Dialog) -> (String, String, String, Option<String>) {
    match d {
        Dialog::Stall { mods, frames, secs } => {
            let who = match mods.as_slice() {
                [(name, _, target)] => format!("{name}'s {target} shader was"),
                _ => format!("shaders from {} were", and_list(&mods.iter().map(|m| m.0.clone()).collect::<Vec<_>>())),
            };
            ("Mod shaders".into(),
             format!("Drawing stalled for {frames} frames ({secs:.1} s) while {who} in use. Mod shaders are off for now."),
             "Restart in Safe Mode".into(), Some("Keep playing without mod shaders".into()))
        }
        Dialog::AfterHang { mods } => ("Safe Mode".into(),
            format!("The game stopped responding last time while {} was in use. It started in Safe Mode: mod shaders are off. You can turn them back on in Mods.", and_list(mods)),
            "OK".into(), None),
    }
}

/// The stall detector fired: mod shaders off for this run at once (so the dialog draws at normal
/// speed), then the dialog. `mods`: (name, id, target) of the overrides that drew.
pub fn stalled(mods: Vec<(String, String, String)>, frames: u32, secs: f64) {
    SESSION_OFF.store(true, Ordering::Relaxed);
    eprintln!("Mod shaders: {frames} stalled frames ({secs:.1} s); off for this run");
    open(Dialog::Stall { mods, frames, secs });
}

/// The player's answer: `confirm` is the first button (Restart in Safe Mode / OK).
pub fn answer(root: &Path, confirm: bool) {
    let Some(d) = DIALOG.lock().ok().and_then(|mut d| d.take()) else { return };
    if let (Dialog::Stall { mods, .. }, true) = (&d, confirm) {
        let names: Vec<String> = mods.iter().map(|m| m.0.clone()).collect();
        let ids: Vec<String> = mods.iter().map(|m| m.1.clone()).collect();
        enter_safe_mode(root, &names, &ids);
        relaunch();
    }
}

/// Starts the game again with the flag and the same arguments, and exits (iOS can't: the setting
/// is written and the player reopens it).
fn relaunch() {
    if cfg!(target_os = "ios") {
        toast("Safe Mode is on. Close and reopen the game.".into());
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != FLAG).collect();
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).arg(FLAG).spawn()) {
        Ok(_) => std::process::exit(0),
        Err(e) => toast(format!("Couldn't restart ({}). Safe Mode is on: mod shaders stay off.", e.kind())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stalled_frame() -> Frame { Frame { total: 0.3, wait: 0.25, drew: true, background: false } }

    #[test]
    fn fifteen_stalled_frames_in_a_row_after_warmup() {
        let mut d = Detector::default();
        for _ in 0..WARMUP_FRAMES { assert_eq!(d.frame(stalled_frame()), None, "warm-up frames don't count"); }
        for _ in 0..STALL_FRAMES - 1 { assert_eq!(d.frame(stalled_frame()), None); }
        let (n, s) = d.frame(stalled_frame()).unwrap();
        assert_eq!(n, STALL_FRAMES);
        assert!((s - 0.3 * STALL_FRAMES as f64).abs() < 1e-9);
        // It starts over.
        assert_eq!(d.frame(stalled_frame()), None);
    }

    #[test]
    fn a_good_frame_resets_the_run() {
        let mut d = Detector { since_load: WARMUP_FRAMES, ..Default::default() };
        for _ in 0..STALL_FRAMES - 1 { assert_eq!(d.frame(stalled_frame()), None); }
        assert_eq!(d.frame(Frame { total: 0.016, wait: 0.012, drew: true, background: false }), None);
        for _ in 0..STALL_FRAMES - 1 { assert_eq!(d.frame(stalled_frame()), None); }
        assert!(d.frame(stalled_frame()).is_some());
    }

    #[test]
    fn what_never_counts() {
        let mut d = Detector { since_load: WARMUP_FRAMES, ..Default::default() };
        for f in [
            Frame { drew: false, ..stalled_frame() },                 // no mod shader drew
            Frame { background: true, ..stalled_frame() },            // minimized / unfocused
            Frame { total: 0.3, wait: 0.1, ..stalled_frame() },       // CPU-bound, not the GPU
            Frame { total: 0.19, wait: 0.18, ..stalled_frame() },     // under the threshold
        ] {
            for _ in 0..STALL_FRAMES * 2 { assert_eq!(d.frame(f), None, "{f:?}"); }
        }
        // A match load starts the warm-up again.
        d.match_loaded();
        for _ in 0..WARMUP_FRAMES { assert_eq!(d.frame(stalled_frame()), None); }
        // One long frame (a window drag, a debugger stop) is not a run.
        assert_eq!(d.frame(Frame { total: 9.0, wait: 9.0, drew: true, background: false }), None);
        assert_eq!(d.frame(Frame { total: 0.016, wait: 0.01, drew: true, background: false }), None);
    }

    #[test]
    fn watchdog_writes_only_for_a_gap_with_overrides_and_takes_it_back() {
        assert_eq!(watch(3.5, true, false), Watch::Write);
        assert_eq!(watch(3.5, false, false), Watch::Nothing, "no mod shader drew");
        assert_eq!(watch(1.0, true, false), Watch::Nothing);
        assert_eq!(watch(5.0, true, true), Watch::Nothing, "written once");
        assert_eq!(watch(0.1, true, true), Watch::Withdraw, "frames came back");
        let dir = std::env::temp_dir().join(format!("rtd6-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(HANG_FILE);
        write_report(&p, &["Glow".into()], &["glow".into()]).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, json!({"mods": ["Glow"], "ids": ["glow"]}));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dialog_wording() {
        let (_, body, a, b) = words(&Dialog::Stall { mods: vec![("Glow".into(), "glow".into(), "sprites".into())], frames: 15, secs: 4.52 });
        assert_eq!(body, "Drawing stalled for 15 frames (4.5 s) while Glow's sprites shader was in use. Mod shaders are off for now.");
        assert_eq!((a.as_str(), b.as_deref()), ("Restart in Safe Mode", Some("Keep playing without mod shaders")));
        let (_, body, ..) = words(&Dialog::Stall { mods: vec![("A".into(), "a".into(), "sprites".into()), ("B".into(), "b".into(), "map".into())], frames: 15, secs: 3.0 });
        assert!(body.contains("while shaders from A and B were in use"), "{body}");
        let (_, body, ok, none) = words(&Dialog::AfterHang { mods: vec!["Glow".into()] });
        assert!(body.starts_with("The game stopped responding last time while Glow was in use. It started in Safe Mode"));
        assert_eq!((ok.as_str(), none), ("OK", None));
    }

    #[test]
    fn permission_is_keyed_by_the_files() {
        let base = std::env::temp_dir().join(format!("rtd6-allow-{}", std::process::id()));
        std::fs::create_dir_all(base.join("assets/shaders")).unwrap();
        std::fs::write(base.join("assets/shaders/a.glsl"), "vec4 rtd6_fragment(vec4 stock) { return stock; }").unwrap();
        let targets: BTreeMap<String, crate::mod_shaders::Hooks> =
            serde_json::from_value(json!({"sprites": {"fragment": "shaders/a.glsl"}})).unwrap();
        let h1 = files_hash(&base, &targets).unwrap();
        let settings = json!({ALLOWED: {"glow": h1.clone()}});
        assert!(allowed(&settings, "glow", &h1));
        assert!(!allowed(&settings, "other", &h1));
        std::fs::write(base.join("assets/shaders/a.glsl"), "vec4 rtd6_fragment(vec4 stock) { return stock * 0.5; }").unwrap();
        let h2 = files_hash(&base, &targets).unwrap();
        assert_ne!(h1, h2);
        assert!(!allowed(&settings, "glow", &h2), "a changed shader asks again");
        std::fs::remove_file(base.join("assets/shaders/a.glsl")).unwrap();
        assert_eq!(files_hash(&base, &targets), None);
        std::fs::remove_dir_all(&base).ok();
        assert!(!all_off(&json!({})) && all_off(&json!({ALL_OFF: true})));
    }
}

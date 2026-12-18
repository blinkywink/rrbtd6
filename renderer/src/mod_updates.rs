//! Newer versions of downloaded mods, found and taken as BTD6 58.2's ModRegistry does
//! (docs/dev/research/mod-versions.md has the decompiles and addresses).
//!
//! The game never installs a newer version by itself. It *finds* them (FindNewerVersionsAsync at
//! the registry's start, again when the Mod Manager opens if a minute has passed
//! (CheckSubscriptionsAsync, ModRegistry..cctor TimeSpan.FromMinutes(1)); and whenever a Content
//! Browser card of a newer version shows, ModPanel.ShowVersionState -> NoteLiveVersion), keeps the
//! newest one per mod (ModInfo.NewerVersion), and shows it: the card's UpdateAvailablePip, the Mod
//! Manager row's Update button, the Mod Manager button's pip until the Mod Manager has been opened
//! (PipEventChecker event 8, HasUnseenNewerVersion; MarkNewerVersionsSeen). The player takes it
//! with Update (TakeVersionAsync: download that version, then delete the old one's cached copy).
//!
//! Here: RustTD6 catalogue mods (mod_catalog.rs; only the ones installed from the catalogue,
//! marked `.catalog.json`) are checked against index.json at start and on Mod Manager open (one
//! request, at most once a minute). NK community downloads (community_mods.rs) have no public
//! version list (the game's check is its signed subscription query), so their newer versions
//! are noticed as NoteLiveVersion notices them: a Content Browser card or page whose package has the
//! same manifest id and a higher version; at start the preview cache on disk (the cards seen
//! before) is gone through again, with no request. Hand-made mods are never looked at.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// `<install>/mods/.mod_updates.json`.
const FILE: &str = ".mod_updates.json";
/// CheckSubscriptionsAsync's gap (ModRegistry..cctor @0x1805894e0: TimeSpan.FromMinutes(1.0)).
pub const RECHECK: Duration = Duration::from_secs(60);

/// An NK download's newer version (ModInfo.NewerVersion: the version's content id).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NkNewer {
    pub code: String,
    pub version: String,
    #[serde(default)]
    pub game_version: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Saved {
    /// Downloaded code -> its newer version.
    #[serde(default)]
    nk: BTreeMap<String, NkNewer>,
    /// Catalogue mod id -> the index's entry (a different version than the one installed).
    #[serde(default)]
    catalog: BTreeMap<String, crate::mod_catalog::CatalogMod>,
    /// What the Mod Manager has shown (ModInfo +0x48): key ("nk:<code>" / "cat:<id>") -> the newer
    /// version's code / version.
    #[serde(default)]
    seen: BTreeMap<String, String>,
}

struct State {
    path: PathBuf,
    saved: Saved,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);
static CHECKING: AtomicBool = AtomicBool::new(false);
static LAST_CHECK: Mutex<Option<Instant>> = Mutex::new(None);
/// Bumped on every change, so open screens know to redraw.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn with<R>(root: &Path, f: impl FnOnce(&mut Saved) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let path = crate::modding::directory(root).join(FILE);
    if g.as_ref().is_none_or(|s| s.path != path) {
        // (A damaged file is kept aside by load_json and the state starts over.)
        let saved = crate::save_file::load_json(&path).unwrap_or_default();
        *g = Some(State { path, saved });
    }
    let s = g.as_mut().expect("loaded above");
    f(&mut s.saved)
}
fn save(root: &Path) {
    let (path, bytes) = with(root, |s| (crate::modding::directory(root).join(FILE), serde_json::to_vec_pretty(s).unwrap_or_default()));
    let _ = crate::save_file::write(&path, &bytes);
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// The registry's start (InitializeAsync -> CheckAndPruneAsync): one check in the background.
pub fn start(root: &Path) {
    if cfg!(test) || std::env::var_os("RRBTD6_AUTOTEST").is_some() || STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    spawn_check(root);
}
/// The Mod Manager opened (ModManagerViewModel.SetService -> CheckSubscriptionsAsync): checks
/// again if the last check is a minute old, and marks what it shows as seen.
pub fn manager_opened(root: &Path) {
    mark_seen(root);
    if cfg!(test) || std::env::var_os("RRBTD6_AUTOTEST").is_some() {
        return;
    }
    let due = LAST_CHECK.lock().unwrap_or_else(|e| e.into_inner()).is_none_or(|t| t.elapsed() >= RECHECK);
    if due {
        spawn_check(root);
    }
    // (Auto-update mods: the same look-up again, once the start's has run.)
    if AUTO_ON.load(Ordering::Relaxed) && !BLOCKED.load(Ordering::Relaxed) && AUTO_RAN.load(Ordering::Relaxed) {
        spawn_auto(root);
    }
}
fn spawn_check(root: &Path) {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    *LAST_CHECK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let root = root.to_owned();
    std::thread::spawn(move || {
        let index = rrbtd6_coop::codes::https_get(crate::mod_catalog::INDEX_URL, crate::mod_catalog::MAX_INDEX)
            .and_then(|b| crate::mod_catalog::parse_index(&b));
        if let Ok(index) = index {
            note_catalog(&root, &index);
        }
        rescan_previews(&root);
        CHECKING.store(false, Ordering::SeqCst);
    });
}

/// FindNewerVersionsAsync for the catalogue: each mod installed from it whose installed version
/// differs from the index's gets the index's entry; the others lose theirs.
pub fn note_catalog(root: &Path, index: &crate::mod_catalog::Index) {
    let installed = crate::mod_catalog::from_catalog(&crate::modding::directory(root));
    with(root, |s| {
        s.catalog.clear();
        for (id, version) in &installed {
            if let Some(m) = index.mods.iter().find(|m| &m.id == id && &m.version != version) {
                s.catalog.insert(id.clone(), m.clone());
            }
        }
    });
    save(root);
}

/// The preview cache's records, each noted as a shown card would be (no requests).
fn rescan_previews(root: &Path) {
    let downloads = crate::community_mods::list(root);
    if downloads.is_empty() {
        return;
    }
    let mut changed = false;
    for (code, p) in crate::community_mods::cached_previews(root) {
        changed |= note_quiet(root, &downloads, &code, &p);
    }
    if changed {
        save(root);
    }
}

/// How a listed version stands against the downloads (ModRegistry.RelationOf @0x180586a80).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Relation {
    /// Not a version of a downloaded mod.
    None,
    /// The downloaded version itself (the card's InstalledIcon).
    Current,
    /// The newer version noted for a download (UpdateAvailablePip; the page's Update).
    Newer,
    /// Another version of a downloaded mod (the page offers to take it).
    Other,
}

fn numeric(v: &str) -> Option<u64> {
    v.trim().parse().ok()
}
/// "58.2" -> (58, 2).
fn major_minor(v: &str) -> Option<(u64, u64)> {
    let mut it = v.trim().split('.');
    Some((it.next()?.parse().ok()?, it.next().unwrap_or("0").parse().ok()?))
}
/// This install's BTD6 version (setup's game_version.json).
fn game_version(root: &Path) -> Option<(u64, u64)> {
    std::fs::read(root.join("game_version.json")).ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["version"].as_str().and_then(major_minor))
}

/// The download a version belongs to: the same manifest id under another code.
fn download_of<'a>(downloads: &'a [crate::community_mods::Info], code: &str, p: &crate::community_mods::Preview) -> Option<&'a crate::community_mods::Info> {
    if p.id.is_empty() {
        return None;
    }
    downloads.iter().find(|d| d.code != code && d.preview.id == p.id)
}

/// NoteLiveVersion (@0x180586180) without saving: `code` is a newer version of a download when
/// its manifest id is the download's, its version number is higher (IsTakeableAfter: later than
/// the installed one) and it needs no newer BTD6 than this install's data. The newest such one
/// stays. True when something changed.
fn note_quiet(root: &Path, downloads: &[crate::community_mods::Info], code: &str, p: &crate::community_mods::Preview) -> bool {
    let Some(d) = download_of(downloads, code, p) else { return false };
    let (Some(have), Some(new)) = (numeric(&d.version), numeric(&p.version)) else { return false };
    if new <= have {
        return false;
    }
    if let (Some(need), Some(ours)) = (major_minor(&p.game_version), game_version(root)) {
        if need > ours {
            return false;
        }
    }
    with(root, |s| {
        let better = s.nk.get(&d.code).is_none_or(|n| n.code != code && numeric(&n.version).is_none_or(|v| new > v));
        if better {
            s.nk.insert(d.code.clone(), NkNewer { code: code.to_owned(), version: p.version.clone(), game_version: p.game_version.clone() });
        }
        better
    })
}
/// ModPanel.ShowVersionState's NoteLiveVersion for a shown card or page.
pub fn note_live(root: &Path, downloads: &[crate::community_mods::Info], code: &str, p: &crate::community_mods::Preview) {
    if note_quiet(root, downloads, code, p) {
        save(root);
    }
}

pub fn relation(root: &Path, downloads: &[crate::community_mods::Info], code: &str, p: Option<&crate::community_mods::Preview>) -> Relation {
    if downloads.iter().any(|d| d.code == code) {
        return Relation::Current;
    }
    if with(root, |s| s.nk.values().any(|n| n.code == code)) {
        return Relation::Newer;
    }
    match p.and_then(|p| download_of(downloads, code, p)) {
        Some(_) => Relation::Other,
        None => Relation::None,
    }
}
/// The download whose newer or other version `code` is.
pub fn replaces(root: &Path, downloads: &[crate::community_mods::Info], code: &str, p: Option<&crate::community_mods::Preview>) -> Option<String> {
    if let Some(old) = with(root, |s| s.nk.iter().find(|(_, n)| n.code == code).map(|(k, _)| k.clone())) {
        return Some(old);
    }
    p.and_then(|p| download_of(downloads, code, p)).map(|d| d.code.clone())
}

pub fn nk_newer(root: &Path, code: &str) -> Option<NkNewer> {
    with(root, |s| s.nk.get(code).cloned())
}
pub fn catalog_newer(root: &Path, id: &str) -> Option<crate::mod_catalog::CatalogMod> {
    with(root, |s| s.catalog.get(id).cloned())
}

/// TakeVersionAsync finished: the old download's note goes (the new code is the download now).
pub fn took_nk(root: &Path, old: &str) {
    with(root, |s| {
        s.nk.remove(old);
        s.seen.remove(&format!("nk:{old}"));
    });
    save(root);
}
pub fn took_catalog(root: &Path, id: &str) {
    with(root, |s| {
        s.catalog.remove(id);
        s.seen.remove(&format!("cat:{id}"));
    });
    save(root);
}
/// A download removed: its note goes too.
pub fn forget_nk(root: &Path, code: &str) {
    took_nk(root, code);
}

/// HasUnseenNewerVersion (@0x180589ea0): a newer version the Mod Manager hasn't shown yet.
pub fn unseen(root: &Path) -> bool {
    with(root, |s| {
        s.nk.iter().any(|(k, n)| s.seen.get(&format!("nk:{k}")) != Some(&n.code))
            || s.catalog.iter().any(|(k, m)| s.seen.get(&format!("cat:{k}")) != Some(&m.version))
    })
}
/// MarkNewerVersionsSeen (@0x180585f60).
pub fn mark_seen(root: &Path) {
    let changed = with(root, |s| {
        let mut seen: BTreeMap<String, String> = s.nk.iter().map(|(k, n)| (format!("nk:{k}"), n.code.clone())).collect();
        seen.extend(s.catalog.iter().map(|(k, m)| (format!("cat:{k}"), m.version.clone())));
        let changed = seen != s.seen;
        s.seen = seen;
        changed
    });
    if changed {
        save(root);
    }
}

// ---- Auto-update mods (RustTD6's setting, on by default; DEVIATIONS.md 7) ----
//
// A few seconds after the game opens, and when the Mod Manager opens (at most once a minute), in
// the background: catalogue mods to the index's version, then each imported NK download: its
// candidate newer versions (the
// mods index's newest entries with its name, and the cached cards) are fetched one at a time with
// the call a card / page uses (the package from NK's CDN, community_mods::fetch_preview), at
// least NK_GAP apart (never several at once); the newest is taken as the page's Update takes it. Between files it
// stops if a match or a co-op room has started.

/// After the game opens.
pub const AUTO_DELAY: Duration = Duration::from_secs(5);
/// Between two NK requests (one at a time).
pub const NK_GAP: Duration = Duration::from_secs(1);
/// The mods index's newest chunks read for candidates (GitHub, not NK).
const INDEX_CHUNKS: usize = 5;
const INDEX_GAP: Duration = Duration::from_millis(400);

static AUTO_ON: AtomicBool = AtomicBool::new(false);
static BLOCKED: AtomicBool = AtomicBool::new(true);
static AUTO_RAN: AtomicBool = AtomicBool::new(false);
static AUTO_RUNNING: AtomicBool = AtomicBool::new(false);
static AUTO_LAST: Mutex<Option<Instant>> = Mutex::new(None);
static PENDING_IMPORT: AtomicBool = AtomicBool::new(false);
static OPENED: Mutex<Option<Instant>> = Mutex::new(None);

/// Every frame from the main loop: the setting, and whether a match or co-op room is on (the job
/// then stops between files). Starts the job once, AUTO_DELAY after the first call.
pub fn set_state(root: &Path, auto: bool, blocked: bool) {
    AUTO_ON.store(auto, Ordering::Relaxed);
    BLOCKED.store(blocked, Ordering::Relaxed);
    if cfg!(test) || std::env::var_os("RRBTD6_AUTOTEST").is_some() {
        return;
    }
    let opened = *OPENED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Instant::now);
    if !blocked && PENDING_IMPORT.swap(false, Ordering::SeqCst) {
        crate::official_mods::refresh_in_background(root);
    }
    if !auto || blocked || opened.elapsed() < AUTO_DELAY || AUTO_RAN.swap(true, Ordering::SeqCst) {
        return;
    }
    spawn_auto(root);
}
/// The job in the background, unless it is running or ran less than RECHECK ago.
fn spawn_auto(root: &Path) {
    let mut last = AUTO_LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_some_and(|t| t.elapsed() < RECHECK) || AUTO_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    *last = Some(Instant::now());
    let root = root.to_owned();
    std::thread::spawn(move || {
        let net = Net {
            get: Box::new(|url, max| rrbtd6_coop::codes::https_get(url, max)),
            fetch: Box::new(|url, tag| rrbtd6_coop::codes::https_fetch(url, crate::community_mods::MAX_BLOB, tag, Duration::from_secs(20))),
            sleep: Box::new(std::thread::sleep),
            now: Box::new(crate::community_mods::now),
            stop: Box::new(|| BLOCKED.load(Ordering::Relaxed) || !AUTO_ON.load(Ordering::Relaxed)),
        };
        let r = auto_update(&root, &net);
        AUTO_RUNNING.store(false, Ordering::SeqCst);
        if r.nk_taken > 0 {
            if BLOCKED.load(Ordering::Relaxed) { PENDING_IMPORT.store(true, Ordering::SeqCst); } else { crate::official_mods::refresh_in_background(&root); }
        }
    });
}

/// What the job reaches the network with (stand-ins in tests).
pub struct Net {
    pub get: Box<dyn Fn(&str, u64) -> Result<Vec<u8>, String> + Send>,
    pub fetch: Box<dyn Fn(&str, Option<&str>) -> Result<rrbtd6_coop::codes::Fetched, String> + Send>,
    pub sleep: Box<dyn Fn(Duration) + Send>,
    pub now: Box<dyn Fn() -> u64 + Send>,
    /// A match or co-op room started, or the setting went off.
    pub stop: Box<dyn Fn() -> bool + Send>,
}
#[derive(Debug, Default, PartialEq)]
pub struct AutoResult {
    pub catalog_taken: usize,
    pub nk_requests: usize,
    pub nk_taken: usize,
    pub stopped: bool,
}

/// The whole job, blocking.
pub fn auto_update(root: &Path, net: &Net) -> AutoResult {
    let mut r = AutoResult::default();
    // Catalogue mods: the index's version, size and SHA-256 checked by install_bytes.
    if (net.stop)() { r.stopped = true; return r; }
    let mods = crate::modding::directory(root);
    let installed = crate::mod_catalog::from_catalog(&mods);
    if !installed.is_empty() {
        if let Ok(index) = (net.get)(crate::mod_catalog::INDEX_URL, crate::mod_catalog::MAX_INDEX).and_then(|b| crate::mod_catalog::parse_index(&b)) {
            note_catalog(root, &index);
            for (id, _) in &installed {
                let Some(m) = catalog_newer(root, id) else { continue };
                if (net.stop)() { r.stopped = true; return r; }
                if (net.get)(&m.download, m.size).and_then(|b| crate::mod_catalog::install_bytes(&mods, &m, &b)).is_ok() {
                    took_catalog(root, id);
                    r.catalog_taken += 1;
                }
            }
        }
    }
    // NK downloads (only the ones imported; a hand-made mod has no code).
    let now = (net.now)();
    let downloads: Vec<_> = crate::community_mods::list(root).into_iter()
        .filter(|d| matches!(crate::community_mods::import_state(root, &d.code), crate::community_mods::Import::Imported(_)))
        .collect();
    let due = &downloads;
    if due.is_empty() {
        return r;
    }
    let items = index_newest(net);
    let dir = crate::community_mods::folder(root);
    let mut last: Option<u64> = None;
    let gap = |net: &Net, last: &mut Option<u64>| {
        // (Spaced from the previous NK request on the job's clock.)
        if let Some(t) = *last {
            let since = Duration::from_millis((net.now)().saturating_sub(t).saturating_mul(1000));
            if since < NK_GAP { (net.sleep)(NK_GAP - since); }
        }
        *last = Some((net.now)());
    };
    for d in due {
        let name = d.name.trim().to_lowercase();
        let mut candidates: Vec<String> = items.iter().filter(|i| i.id != d.code && i.name.trim().to_lowercase() == name).map(|i| i.id.clone()).collect();
        candidates.dedup();
        for code in candidates {
            if (net.stop)() { r.stopped = true; return r; }
            let fresh = crate::community_mods::read_preview(&dir, &code).filter(|p| now.saturating_sub(p.fetched) < crate::community_mods::REFETCH_SECS && p.preview.is_some());
            let rec = match fresh {
                Some(p) => Some(p),
                None => {
                    gap(net, &mut last);
                    r.nk_requests += 1;
                    crate::community_mods::fetch_preview(&dir, &code, (net.now)(), |u, t| (net.fetch)(u, t)).ok()
                }
            };
            if let Some(p) = rec.and_then(|x| x.preview) {
                if note_quiet(root, &downloads, &code, &p) { save(root); }
            }
        }
        // Take the newest noted version, as the page's Update does.
        if let Some(n) = nk_newer(root, &d.code) {
            if (net.stop)() { r.stopped = true; return r; }
            gap(net, &mut last);
            r.nk_requests += 1;
            if crate::community_mods::add_with(&dir, &n.code, (net.now)(), |u, t| (net.fetch)(u, t)).is_ok()
                && crate::community_mods::retire(root, &d.code).is_ok() {
                r.nk_taken += 1;
            }
        }
    }
    r
}

/// The mods index's newest entries (meta.json, then up to INDEX_CHUNKS chunks of "newest").
fn index_newest(net: &Net) -> Vec<crate::community_index::Item> {
    use crate::community_index::{parse_chunk, parse_meta, Kind, BRANCH_URL, MAX_CHUNK, MAX_META};
    let base = format!("{BRANCH_URL}mods/");
    let Ok(meta) = (net.get)(&format!("{base}meta.json"), MAX_META).and_then(|b| parse_meta(Kind::Mods, &b)) else { return Vec::new() };
    let chunks = meta.sorts.get("newest").map_or(0, |s| s.chunks).min(INDEX_CHUNKS);
    let mut out = Vec::new();
    for n in 0..chunks {
        if (net.stop)() { break; }
        (net.sleep)(INDEX_GAP);
        match (net.get)(&format!("{base}newest/{n}.json"), MAX_CHUNK).and_then(|b| parse_chunk(Kind::Mods, "newest", n, meta.chunk_size, &b)) {
            Ok(items) => out.extend(items),
            Err(_) => break,
        }
    }
    out
}

/// ModVersionLabel (GameEditorHelpers @0x180ad9e50): "v{0}" (VX), or "v{0}, {1}" (VXGameX)
/// with the game version the package was made in.
pub fn version_label(version: &str, game_version: &str) -> String {
    if game_version.trim().is_empty() { format!("v{version}") } else { format!("v{version}, {game_version}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::community_mods::{Info, Preview};

    fn info(code: &str, id: &str, version: &str) -> Info {
        Info { code: code.into(), name: "M".into(), version: version.into(), game_version: "58.0".into(), description: String::new(), icon_layers: 0, icon: None,
            preview: Preview { id: id.into(), version: version.into(), ..Default::default() }, path: PathBuf::new(), fetched: 0 }
    }
    fn preview(id: &str, version: &str, game: &str) -> Preview {
        Preview { id: id.into(), version: version.into(), game_version: game.into(), ..Default::default() }
    }
    /// The update state is one per process (`STATE`, keyed by the mods folder), as the game has
    /// one install. Tests that use it take turns, or one test's note can be dropped when another
    /// loads its own folder in between (the stop test then never reached its stop check).
    fn one_at_a_time() -> std::sync::MutexGuard<'static, ()> {
        static TURN: Mutex<()> = Mutex::new(());
        TURN.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rrbtd6-mod-updates-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("data")).unwrap();
        std::fs::write(d.join("data/game_version.json"), r#"{"version":"58.2.0"}"#).unwrap();
        d.join("data")
    }

    #[test]
    fn mod_newer_versions_are_noted_like_note_live_version() {
        let _turn = one_at_a_time();
        let root = temp("note");
        let downloads = vec![info("AAAAAAA", "abc", "2")];
        // (Another mod, an older or equal version, and one needing a newer BTD6 are not newer.)
        for (code, p) in [("BBBBBBB", preview("zzz", "9", "")), ("CCCCCCC", preview("abc", "2", "")), ("DDDDDDD", preview("abc", "1", "")),
                          ("EEEEEEE", preview("abc", "5", "59.0"))] {
            note_live(&root, &downloads, code, &p);
        }
        assert_eq!(nk_newer(&root, "AAAAAAA"), None);
        assert_eq!(relation(&root, &downloads, "DDDDDDD", Some(&preview("abc", "1", ""))), Relation::Other);
        assert_eq!(relation(&root, &downloads, "BBBBBBB", Some(&preview("zzz", "9", ""))), Relation::None);
        note_live(&root, &downloads, "FFFFFFF", &preview("abc", "3", "58.1"));
        note_live(&root, &downloads, "GGGGGGG", &preview("abc", "4", "58.2"));
        // (The newest stays.)
        note_live(&root, &downloads, "FFFFFFF", &preview("abc", "3", "58.1"));
        assert_eq!(nk_newer(&root, "AAAAAAA").map(|n| n.code), Some("GGGGGGG".into()));
        assert_eq!(relation(&root, &downloads, "GGGGGGG", None), Relation::Newer);
        assert_eq!(relation(&root, &downloads, "AAAAAAA", None), Relation::Current);
        assert_eq!(replaces(&root, &downloads, "GGGGGGG", None).as_deref(), Some("AAAAAAA"));
        // The Mod Manager button's pip until the Mod Manager shows it; a newer note shows it again.
        assert!(unseen(&root));
        mark_seen(&root);
        assert!(!unseen(&root));
        took_nk(&root, "AAAAAAA");
        assert_eq!(nk_newer(&root, "AAAAAAA"), None);
        assert!(!unseen(&root));
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    fn blob(json: &str) -> Vec<u8> {
        use base64::Engine;
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(json.as_bytes()).unwrap();
        base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap()).into_bytes()
    }
    fn pkg(version: u32) -> String {
        format!(r#"{{"modPackage":{{"manifest":{{"id":"abc","name":"Fast Darts","version":"{version}","gameVersion":"58.0"}}}}}}"#)
    }
    /// A download AAAAAAA (v1) imported, an index listing BBBBBBB (v2, same name); a fake clock
    /// that only moves when the job sleeps; `stop_after`: requests before a match "starts".
    fn auto_setup(name: &str) -> PathBuf {
        let root = temp(name);
        let dir = crate::community_mods::folder(&root);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("AAAAAAA.json"), pkg(1)).unwrap();
        let mods = crate::modding::directory(&root).join("btd6-abc");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join(".btd6_official.json"), serde_json::json!({"source": dir.join("AAAAAAA.json").to_string_lossy()}).to_string()).unwrap();
        root
    }
    fn fake(clock: std::sync::Arc<std::sync::atomic::AtomicU64>, log: std::sync::Arc<Mutex<Vec<(String, u64)>>>, stop_after: usize) -> Net {
        let (c1, c2, c3, l1, l2) = (clock.clone(), clock.clone(), clock, log.clone(), log);
        Net {
            get: Box::new(|url, _| {
                if url.ends_with("meta.json") {
                    Ok(br#"{"index":"mods","chunk_size":96,"sorts":{"newest":{"count":2,"chunks":1}}}"#.to_vec())
                } else if url.ends_with("newest/0.json") {
                    Ok(br#"{"index":"mods","sort":"newest","n":0,"items":[{"id":"BBBBBBB","name":"Fast Darts"},{"id":"CCCCCCC","name":"Other"}]}"#.to_vec())
                } else { Err("offline".into()) }
            }),
            fetch: Box::new(move |url, _| {
                l1.lock().unwrap().push((url.to_owned(), c1.load(Ordering::SeqCst)));
                Ok(rrbtd6_coop::codes::Fetched { status: 200, etag: None, body: blob(&pkg(2)) })
            }),
            sleep: Box::new(move |d| { c2.fetch_add(d.as_secs().max(1), Ordering::SeqCst); }),
            now: Box::new(move || c3.load(Ordering::SeqCst)),
            stop: Box::new(move || l2.lock().unwrap().len() >= stop_after),
        }
    }

    #[test]
    fn mod_auto_update_takes_the_newest_version_one_request_at_a_time() {
        let _turn = one_at_a_time();
        use std::sync::Arc;
        let root = auto_setup("auto");
        let clock = Arc::new(AtomicU64::new(1_000_000));
        let log = Arc::new(Mutex::new(Vec::new()));
        let r = auto_update(&root, &fake(clock.clone(), log.clone(), usize::MAX));
        assert_eq!((r.nk_requests, r.nk_taken, r.stopped), (2, 1, false), "{r:?}");
        let dir = crate::community_mods::folder(&root);
        assert!(dir.join("BBBBBBB.json").is_file() && !dir.join("AAAAAAA.json").exists());
        // One request at a time, at least NK_GAP apart.
        let at: Vec<u64> = log.lock().unwrap().iter().map(|(_, t)| *t).collect();
        assert!(at.windows(2).all(|w| w[1] - w[0] >= NK_GAP.as_secs()), "{at:?}");
        // Every run looks again (no day limit); now up to date, nothing more is taken.
        let mods = crate::modding::directory(&root).join("btd6-abc");
        std::fs::write(mods.join(".btd6_official.json"), serde_json::json!({"source": dir.join("BBBBBBB.json").to_string_lossy()}).to_string()).unwrap();
        clock.fetch_add(3600, Ordering::SeqCst);
        let r = auto_update(&root, &fake(clock.clone(), log.clone(), usize::MAX));
        assert_eq!(r.nk_taken, 0);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn mod_auto_update_stops_between_files_when_a_match_starts() {
        let _turn = one_at_a_time();
        use std::sync::Arc;
        let root = auto_setup("stop");
        let clock = Arc::new(AtomicU64::new(1_000_000));
        let log = Arc::new(Mutex::new(Vec::new()));
        let r = auto_update(&root, &fake(clock, log.clone(), 1));
        assert!(r.stopped);
        assert_eq!((r.nk_requests, r.nk_taken), (1, 0));
        assert!(crate::community_mods::folder(&root).join("AAAAAAA.json").is_file());
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[test]
    fn a_damaged_mod_updates_file_starts_over_and_is_kept_aside() {
        let _turn = one_at_a_time();
        for (n, damage) in crate::save_file::tests::DAMAGE.iter().enumerate() {
            let root = temp(&format!("damaged-{n}"));
            let file = crate::modding::directory(&root).join(FILE);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, damage).unwrap();
            assert!(with(&root, |s| s.nk.is_empty() && s.catalog.is_empty() && s.seen.is_empty()));
            assert_eq!(std::fs::read(crate::save_file::damaged_copy(&file)).unwrap(), *damage);
            with(&root, |s| { s.seen.insert("nk:AAAAAAA".into(), "2".into()); });
            save(&root);
            let saved: Saved = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            assert_eq!(saved.seen.get("nk:AAAAAAA").map(String::as_str), Some("2"));
            let _ = std::fs::remove_dir_all(root.parent().unwrap());
        }
    }

    #[test]
    fn mod_version_labels_read_as_the_game_formats_them() {
        assert_eq!(version_label("4", ""), "v4");
        assert_eq!(version_label("4", "58.0"), "v4, 58.0");
    }
}

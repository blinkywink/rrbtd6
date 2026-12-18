//! BTD6 community mods added by code (the Mods screen's Community tab; docs/dev/COMMUNITY_MODS.md).
//!
//! A player pastes a mod's code (or its https://join.btd6.com/Mod/<code> link). Add does what BTD6
//! 58.0's PlayerContentManager.DownloadContentData does for a mod, anonymously: one plain GET of
//! `https://static-api.nkstatic.com/appdocs/11/es/mods/<code>` (NK's public CDN: no account, no
//! session, no headers but a generic User-Agent and the cached ETag), Base64 -> zlib -> JSON
//! (`ModContentModel { modPackage }`). The JSON is written as plain text to RustTD6's own folder
//! `<install>/mods_btd6_community/<code>.json` (never BTD6's save folders) and
//! tools/assets/official_mods.py imports it like a mod BTD6 saved (mods/btd6-<id>, or greyed with
//! its reasons when it can't be reproduced exactly).
//!
//! Codes, from the 58.0 decompiles: ContentBrowser.RunSearch trims the typed text
//! (String.Trim), first tries BrowserBase.TryReadShareLink (for each ContentType, ShareLinkAt
//! finds the last ordinal "https://join.btd6.com/<ContentType>/" and takes the 7 characters after
//! it), else uses the trimmed text itself; ContentBrowserLoader.IsValidContentId requires exactly 7
//! characters matching `^[a-zA-Z]+$`. That text is the content id the CDN path takes as is (no
//! case change anywhere on the way): the share code IS the content id. ContentType names:
//! Challenge, Odyssey, Map, Mod, Game.
//!
//! Politeness (memory note: NK rate-limits by IP): only a click sends a request, one at a time,
//! never two within MIN_GAP_SECS, never a retry loop, and the same code is not fetched again within
//! REFETCH_SECS (the CDN's own max-age=1200); a recent answer, found or not found, is reused.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

pub const CDN_MODS: &str = "https://static-api.nkstatic.com/appdocs/11/es/mods/";
/// BrowserBase.ShareUrlPrefix's host (`{0}/{1}/` with the ContentType name).
const SHARE_HOST: &str = "https://join.btd6.com";
const CONTENT_TYPES: [&str; 5] = ["Challenge", "Odyssey", "Map", "Mod", "Game"];
pub const CODE_LEN: usize = 7;
pub const FOLDER: &str = "mods_btd6_community";
const STATE: &str = ".state";
/// Download and unpacked sizes the client accepts.
pub(crate) const MAX_BLOB: u64 = 4 * 1024 * 1024;
const MAX_JSON: u64 = 16 * 1024 * 1024;
pub const REFETCH_SECS: u64 = 20 * 60;
pub const MIN_GAP_SECS: u64 = 5;
const TIMEOUT: Duration = Duration::from_secs(20);

/// `<install>/mods_btd6_community` (beside mods/). RRBTD6_COMMUNITY_DIR overrides it in autotests.
pub fn folder(root: &Path) -> PathBuf {
    if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
        if let Some(d) = std::env::var_os("RRBTD6_COMMUNITY_DIR") { return PathBuf::from(d); }
    }
    root.parent().unwrap_or(root).join(FOLDER)
}

/// Whether any code was downloaded (the import then has something to read).
pub fn has_files(root: &Path) -> bool {
    std::fs::read_dir(folder(root)).into_iter().flatten().flatten().any(|e| e.path().is_file() && is_package_name(&e.file_name().to_string_lossy()))
}
fn is_package_name(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(|c| c.len() == CODE_LEN && c.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// Check the selected download again at click time, even if the browser was
/// already open when another window finished adding it.
pub fn installed(root: &Path, code: &str) -> bool {
    valid_id(code) && folder(root).join(format!("{code}.json")).is_file()
}

/// The content id a typed code or share link stands for, as BTD6 reads it (see the module notes).
pub fn parse_code(text: &str) -> Result<String, String> {
    parse_code_of(text, "Mod")
}
/// The same for another content type's share link ("Challenge": join.btd6.com/Challenge/<code>).
pub fn parse_code_of(text: &str, kind: &str) -> Result<String, String> {
    let noun = kind.to_lowercase();
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("Type or paste a BTD6 {noun} code first."));
    }
    // A share link: the last "https://join.btd6.com/<Type>/" wins (ShareLinkAt keeps the
    // rightmost match across types), then 7 characters that must pass IsValidContentId.
    let mut best: Option<(usize, &str, Option<String>)> = None;
    for t in CONTENT_TYPES {
        let prefix = format!("{SHARE_HOST}/{t}/");
        if let Some(at) = text.rfind(&prefix) {
            let rest = &text[at + prefix.len()..];
            let id = rest.get(..CODE_LEN).filter(|s| valid_id(s)).map(str::to_owned);
            if id.is_some() && best.as_ref().is_none_or(|(b, _, _)| at > *b) {
                best = Some((at, t, id));
            }
        }
    }
    if let Some((_, t, Some(id))) = best {
        return if t == kind { Ok(id) } else { Err(format!("That's a link to a BTD6 {}, not a {noun}.", t.to_lowercase())) };
    }
    if valid_id(text) {
        return Ok(text.to_owned());
    }
    Err(format!("A BTD6 {noun} code is 7 letters, like ABCDEFG (or paste its join.btd6.com/{kind} link)."))
}
/// ContentBrowserLoader.IsValidContentId: 7 characters, `^[a-zA-Z]+$`.
fn valid_id(s: &str) -> bool {
    s.len() == CODE_LEN && s.bytes().all(|b| b.is_ascii_alphabetic())
}

/// PlayerContentManager.DecompressAndDeserialise for a mod: Base64 -> zlib -> JSON, which must be
/// a ModContentModel `{"modPackage": {"manifest": {...}, ...}}`.
pub fn decode(body: &[u8]) -> Result<serde_json::Value, String> {
    use base64::Engine;
    use std::io::Read;
    let text: Vec<u8> = body.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let packed = base64::engine::general_purpose::STANDARD.decode(&text).map_err(|_| "The download isn't a BTD6 content file (not Base64).".to_owned())?;
    let mut json = Vec::new();
    flate2::read::ZlibDecoder::new(&packed[..]).take(MAX_JSON + 1).read_to_end(&mut json)
        .map_err(|_| "The download isn't a BTD6 content file (not zlib data).".to_owned())?;
    if json.len() as u64 > MAX_JSON {
        return Err("The mod unpacks too big.".into());
    }
    let json = json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&json);
    let value: serde_json::Value = serde_json::from_slice(json).map_err(|_| "The download isn't valid BTD6 content (not JSON).".to_owned())?;
    if !value["modPackage"]["manifest"].is_object() {
        let what = if value.get("customMapModel").is_some() { "a map" } else if value.is_object() { "not a mod" } else { "not BTD6 content" };
        return Err(format!("That code's content is {what}, not a BTD6 mod package."));
    }
    Ok(value)
}

/// What the Community tab shows of a downloaded mod (its package manifest).
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub code: String,
    pub name: String,
    pub version: String,
    pub game_version: String,
    pub description: String,
    /// The Icon Studio icon's visible layers.
    pub icon_layers: usize,
    /// The manifest's icon (ModIconModel; drawn by mod_icon.rs).
    pub icon: Option<crate::mod_icon::Icon>,
    /// What the package changes (preview_of).
    pub preview: Preview,
    pub path: PathBuf,
    /// Unix seconds of the last download / check.
    pub fetched: u64,
}

fn text(v: &serde_json::Value, max: usize) -> String {
    let s: String = v.as_str().unwrap_or_default().chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect();
    s.trim().to_owned()
}

/// The downloaded mods, newest first.
pub fn list(root: &Path) -> Vec<Info> {
    let dir = folder(root);
    let mut out: Vec<Info> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        if !is_package_name(&name) { return None; }
        let code = name[..CODE_LEN].to_owned();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?;
        let m = &v["modPackage"]["manifest"];
        let layers = m["icon"]["layers"].as_array().map_or(0, |l| l.iter().filter(|x| x["hidden"] != true).count());
        let title = text(&m["name"], 80);
        Some(Info {
            name: if title.is_empty() { format!("Mod {code}") } else { title },
            version: match &m["version"] { serde_json::Value::Number(n) => n.to_string(), v => text(v, 32) }, game_version: text(&m["gameVersion"], 32), description: text(&m["description"], 1024),
            icon_layers: layers, icon: crate::mod_icon::Icon::parse(&m["icon"]), preview: preview_of(&v["modPackage"]),
            fetched: read_state(&dir, &code).fetched, path: e.path(), code,
        })
    }).collect();
    out.sort_by(|a, b| b.fetched.cmp(&a.fetched).then(a.code.cmp(&b.code)));
    out
}

/// The cache record kept per code beside the packages (`.state/<code>.json`; the import only
/// reads files at the folder's top level).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub fetched: u64,
    /// The last answer was "no such content" (404 / 410).
    #[serde(default)]
    pub missing: bool,
}
fn read_state(dir: &Path, code: &str) -> State {
    std::fs::read(dir.join(STATE).join(format!("{code}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn write_state(dir: &Path, code: &str, s: &State) -> Result<(), String> {
    crate::save_file::write_json(&dir.join(STATE).join(format!("{code}.json")), s).map_err(|e| e.to_string())
}

/// How an Add went.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Downloaded (new, or changed since the cached copy).
    Downloaded,
    /// The server said the cached copy is current (304).
    Unchanged,
    /// Checked less than REFETCH_SECS ago: the cached copy, no request (seconds since).
    Recent(u64),
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
fn ago(secs: u64) -> String {
    if secs < 90 { "just now".into() } else { format!("{} minutes ago", secs / 60) }
}

/// Adds `code` (already parsed) into `dir`: the cache rules, then at most one `fetch(url,
/// if_none_match)`. `fetch` is coop's https_fetch in the client, a stand-in in tests.
pub fn add_with(dir: &Path, code: &str, now: u64, fetch: impl FnOnce(&str, Option<&str>) -> Result<rrbtd6_coop::codes::Fetched, String>) -> Result<Outcome, String> {
    if !valid_id(code) {
        return Err("A BTD6 mod code is 7 letters.".into());
    }
    let path = dir.join(format!("{code}.json"));
    let state = read_state(dir, code);
    let have = path.is_file();
    let since = now.saturating_sub(state.fetched);
    if state.fetched > 0 && since < REFETCH_SECS {
        if state.missing {
            return Err(format!("No BTD6 mod has the code {code} (checked {}). Codes are 7 letters and case-sensitive; check it, or ask its maker for the code again.", ago(since)));
        }
        if have {
            return Ok(Outcome::Recent(since));
        }
    }
    let url = format!("{CDN_MODS}{code}");
    let tag = if have { state.etag.as_deref() } else { None };
    let r = fetch(&url, tag).map_err(|e| format!("Couldn't reach Ninja Kiwi's content server ({e}). Check your internet connection; nothing was changed."))?;
    match r.status {
        200..=299 => {
            let value = decode(&r.body)?;
            crate::save_file::write(&path, &serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            write_state(dir, code, &State { etag: r.etag, fetched: now, missing: false })?;
            Ok(Outcome::Downloaded)
        }
        304 if have => {
            write_state(dir, code, &State { etag: r.etag.or(state.etag), fetched: now, missing: false })?;
            Ok(Outcome::Unchanged)
        }
        404 | 410 => {
            // (A code downloaded before keeps its copy; the server no longer has it.)
            write_state(dir, code, &State { etag: state.etag, fetched: now, missing: !have })?;
            if have {
                return Err(format!("Ninja Kiwi's server no longer has {code} (deleted or replaced by its maker). Your downloaded copy stays until you remove it."));
            }
            Err(format!("No BTD6 mod has the code {code}. Codes are 7 letters and case-sensitive (BTD6 shows them in capitals); it may also have been deleted by its maker."))
        }
        429 => Err("Ninja Kiwi's server asked to slow down. Wait a few minutes before adding another mod.".into()),
        n => Err(format!("Ninja Kiwi's content server answered {n}. Try again later; nothing was changed.")),
    }
}

/// Removes a downloaded code: its package, its cache record, the mod the import made from it, and
/// its line in the import report. Returns the removed mod ids (folder names under mods/).
pub fn remove(root: &Path, code: &str) -> Result<Vec<String>, String> {
    if !valid_id(code) {
        return Err("Not a mod code.".into());
    }
    let dir = folder(root);
    let file = dir.join(format!("{code}.json"));
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Couldn't delete {}: {e}", file.display())),
    }
    let _ = std::fs::remove_file(dir.join(STATE).join(format!("{code}.json")));
    crate::mod_updates::forget_nk(root, code);
    let mods = crate::modding::directory(root);
    let mut removed = Vec::new();
    for e in std::fs::read_dir(&mods).into_iter().flatten().flatten() {
        if imported_from(&e.path(), code) {
            if std::fs::remove_dir_all(e.path()).is_ok() {
                removed.push(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    // The import report's line for it (the next import rewrites the report anyway).
    let report = mods.join(".btd6_official_import.json");
    if let Some(mut v) = std::fs::read(&report).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
        for key in ["skipped", "imported"] {
            if let Some(a) = v[key].as_array_mut() {
                a.retain(|s| !is_source(s["source"].as_str().unwrap_or_default(), code));
            }
        }
        let _ = std::fs::write(&report, serde_json::to_vec_pretty(&v).unwrap_or_default());
    }
    Ok(removed)
}

/// A version replaced by a newer one (TakeVersionAsync's PlayerContentManager.DeleteCachedMod):
/// its package and cache record go; the mod imported from it stays until the next import
/// rewrites it from the new version (the same manifest id, so the same mods/btd6-<id>).
pub fn retire(root: &Path, code: &str) -> Result<(), String> {
    if !valid_id(code) {
        return Err("Not a mod code.".into());
    }
    let dir = folder(root);
    let file = dir.join(format!("{code}.json"));
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Couldn't delete {}: {e}", file.display())),
    }
    let _ = std::fs::remove_file(dir.join(STATE).join(format!("{code}.json")));
    crate::mod_updates::took_nk(root, code);
    Ok(())
}

/// Every package preview in the cache (the cards seen before), for mod_updates' start check.
pub fn cached_previews(root: &Path) -> Vec<(String, Preview)> {
    let d = folder(root).join(PREVIEW);
    std::fs::read_dir(&d).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let code = name.strip_suffix(".json").filter(|c| valid_id(c))?.to_owned();
        let r: PreviewRecord = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?;
        Some((code, r.preview?))
    }).collect()
}

/// A source path the import recorded is this code's download (<...>/mods_btd6_community/<code>.json).
fn is_source(source: &str, code: &str) -> bool {
    let p = Path::new(source);
    p.file_name().is_some_and(|n| n.to_string_lossy() == format!("{code}.json"))
        && p.parent().and_then(Path::file_name).is_some_and(|n| n.to_string_lossy() == FOLDER || std::env::var_os("RRBTD6_COMMUNITY_DIR").is_some())
}
fn imported_from(mod_dir: &Path, code: &str) -> bool {
    std::fs::read(mod_dir.join(".btd6_official.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_some_and(|m| is_source(m["source"].as_str().unwrap_or_default(), code))
}

/// The RustTD6 import of a BTD6 mod a SimRecorder recording played with (header
/// `btd6_mods=<CODE>`, scenario "btd6_mods"): the folder under `mods` whose .btd6_official.json
/// source is a `<CODE>.json` (from any folder, so the replay's import can read the download with
/// `--source`), and its mod.json. Content ids are case-sensitive (see the module notes).
pub fn imported_manifest(mods: &Path, code: &str) -> Result<crate::modding::Manifest, String> {
    let want = format!("{code}.json");
    for e in std::fs::read_dir(mods).map_err(|e| format!("{}: {e}", mods.display()))?.flatten() {
        let Some(m) = std::fs::read(e.path().join(".btd6_official.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { continue };
        if Path::new(m["source"].as_str().unwrap_or_default()).file_name().is_some_and(|n| n.to_string_lossy() == want) {
            let path = e.path().join("mod.json");
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            return crate::modding::Manifest::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()));
        }
    }
    Err(format!("no mod in {} was imported from {want} (python -I tools/assets/official_mods.py import local_extracted --source <dir>/{want}; a refused mod can't be replayed)", mods.display()))
}

/// Where a downloaded mod stands with the import.
#[derive(Clone, Debug, PartialEq)]
pub enum Import {
    /// Imported as mods/<id> (switch it on in the All tab).
    Imported(String),
    /// Left out, with the import's reasons.
    Skipped(Vec<String>),
    /// Not imported yet (the import is running, or hasn't run since the download).
    Pending,
}
pub fn import_state(root: &Path, code: &str) -> Import {
    let mods = crate::modding::directory(root);
    if let Some(id) = std::fs::read_dir(&mods).into_iter().flatten().flatten().find(|e| imported_from(&e.path(), code)) {
        return Import::Imported(id.file_name().to_string_lossy().into_owned());
    }
    match crate::official_mods::skipped(&mods).into_iter().find(|s| is_source(&s.source, code)) {
        Some(s) => Import::Skipped(s.why),
        None => Import::Pending,
    }
}

/// The Add button's background job: one request at a time, spaced MIN_GAP_SECS apart.
pub struct Worker {
    tx: mpsc::Sender<(String, Result<Outcome, String>)>,
    rx: mpsc::Receiver<(String, Result<Outcome, String>)>,
    pub busy: Option<String>,
    last: Option<std::time::Instant>,
}
impl Default for Worker {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, busy: None, last: None }
    }
}
impl Worker {
    /// Starts adding `code` (parsed), or says why not now.
    pub fn add(&mut self, root: &Path, code: String) -> Result<(), String> {
        if let Some(c) = &self.busy {
            return Err(format!("Still adding {c}..."));
        }
        let dir = folder(root);
        // (No request is sent for a code checked in the last 20 minutes, so no gap is needed.)
        let fresh = { let s = read_state(&dir, &code); s.fetched == 0 || now().saturating_sub(s.fetched) >= REFETCH_SECS };
        if fresh && self.last.is_some_and(|t| t.elapsed() < Duration::from_secs(MIN_GAP_SECS)) {
            return Err("Wait a few seconds before adding another mod.".into());
        }
        if fresh {
            self.last = Some(std::time::Instant::now());
        }
        self.busy = Some(code.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = add_with(&dir, &code, now(), |url, tag| rrbtd6_coop::codes::https_fetch(url, MAX_BLOB, tag, TIMEOUT));
            let _ = tx.send((code, r));
        });
        Ok(())
    }
    pub fn poll(&mut self) -> Option<(String, Result<Outcome, String>)> {
        let done = self.rx.try_recv().ok()?;
        self.busy = None;
        Some(done)
    }
}

// ---- The browsable list: the indexer's chunked mods lists (community_index.rs) ----
//
// tools/assets/index_community_mods.py (run by the maintainer, signed in with their own BTD6
// linking code) pages through BTD6's Mods search and publishes, per sort, chunks of minimal
// records (code, name, created, plays, upvotes) on the catalogue's `community` branch. The tab
// loads only the chunks the player pages to (community_index::Loader); `Listing` is what is loaded
// of the sort shown. A mod's description, version and icon come from its package on NK's CDN
// (Previews below); Add downloads it as above. (community.json, the old single file, is still
// read by RRBTD6_COMMUNITY_LISTING autotests.)

const MAX_LISTING: u64 = 4 * 1024 * 1024;
const MAX_LISTED: usize = 20_000;

#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq, Default)]
pub struct Listed {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    /// UTC ISO-8601 ("2026-11-30T12:00:00Z").
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub mod_type: String,
    #[serde(default)]
    pub plays: u64,
    #[serde(default)]
    pub upvotes: u64,
    /// The listing's other public counts (PlayerContentInfo.stats / rawAccolades).
    #[serde(default)]
    pub players: u64,
    #[serde(default)]
    pub wins: u64,
    #[serde(default)]
    pub winners: u64,
    #[serde(default)]
    pub losses: u64,
    #[serde(default)]
    pub restarts: u64,
    #[serde(default)]
    pub awesome: u64,
    #[serde(default)]
    pub fun: u64,
    /// When the current version was published (versionCreatedAt), UTC ISO-8601.
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub version_index: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Listing {
    pub community_version: u32,
    /// How many the sort lists in all (the chunks not loaded yet included); None: `mods`.
    #[serde(skip)]
    pub listed: Option<u64>,
    /// Entries loaded with the other sorts (found by code, not listed).
    #[serde(skip)]
    pub known: Vec<Listed>,
    #[serde(default)]
    pub updated: Option<String>,
    /// The search's total hit count when it was indexed.
    #[serde(default)]
    pub total: Option<u64>,
    pub mods: Vec<Listed>,
}

/// community.json, checked: version 1; entries with a bad code, name or field are left out, the
/// rest deduplicated by code.
pub fn parse_listing(bytes: &[u8]) -> Result<Listing, String> {
    if bytes.len() as u64 > MAX_LISTING {
        return Err("The community list is too big".into());
    }
    let mut l: Listing = serde_json::from_slice(bytes).map_err(|e| format!("The community list isn't valid: {e}"))?;
    if l.community_version != 1 {
        return Err(format!("This client reads community list version 1, not {}", l.community_version));
    }
    let plain = |s: &str, n: usize| s.chars().count() <= n && !s.chars().any(char::is_control);
    l.mods.retain(|m| {
        valid_id(&m.id) && !m.name.trim().is_empty() && plain(&m.name, 80) && plain(&m.author, 64) && plain(&m.created, 32)
            && plain(&m.game_version, 16) && plain(&m.mod_type, 16) && plain(&m.updated, 32)
    });
    let mut seen = std::collections::HashSet::new();
    l.mods.retain(|m| seen.insert(m.id.clone()));
    l.mods.truncate(MAX_LISTED);
    Ok(l)
}

/// The list's orders (the tab's sort buttons, the indexer's sorts): most upvoted first by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Popular,
    Played,
    Newest,
}
impl Sort {
    pub const ALL: [(Sort, &'static str, &'static str); 3] = [(Sort::Popular, "SortPopular", "Most upvoted"), (Sort::Played, "SortPlayed", "Most played"),
        (Sort::Newest, "SortNewest", "Newest")];
    /// The indexer's chunk folder for this order.
    pub fn key(self) -> &'static str {
        match self {
            Sort::Popular => "upvotes",
            Sort::Played => "plays",
            Sort::Newest => "newest",
        }
    }
}
impl Listing {
    /// A listed or otherwise loaded mod by code.
    pub fn find(&self, id: &str) -> Option<&Listed> {
        self.mods.iter().chain(self.known.iter()).find(|m| m.id == id)
    }
}
impl From<&crate::community_index::Item> for Listed {
    fn from(i: &crate::community_index::Item) -> Self {
        Listed { id: i.id.clone(), name: i.name.clone(), author: i.author.clone(), created: i.created.clone(), game_version: String::new(), mod_type: String::new(),
            plays: i.plays, upvotes: i.upvotes, players: 0, wins: 0, winners: 0, losses: 0, restarts: 0, awesome: 0, fun: 0, updated: String::new(), version_index: None }
    }
}
/// What is loaded of the mods index in `sort`'s order: None while its first rows are on their way,
/// the reason when they can't come.
pub fn listing_from(p: &crate::community_index::Pager, sort: Sort) -> Option<Result<Listing, String>> {
    let meta = match p.meta.as_ref()? {
        Ok(m) => m,
        Err(e) => return Some(Err(e.clone())),
    };
    let rows = p.rows(sort.key());
    if rows.is_empty() && p.count(sort.key()) > 0 {
        return p.error(sort.key()).map(Err);
    }
    let ids: std::collections::HashSet<&str> = rows.iter().map(|m| m.id.as_str()).collect();
    let mut known: Vec<Listed> = Vec::new();
    for s in Sort::ALL {
        if s.0 != sort {
            for m in p.rows(s.0.key()) {
                if !ids.contains(m.id.as_str()) && !known.iter().any(|k| k.id == m.id) {
                    known.push(m.into());
                }
            }
        }
    }
    Some(Ok(Listing { community_version: 1, updated: meta.updated.clone(), total: meta.total, listed: Some(p.count(sort.key()) as u64),
        known, mods: rows.into_iter().map(Listed::from).collect() }))
}
impl Listed {
    /// The last publish: the current version's date, else the first.
    pub fn last_update(&self) -> &str {
        if self.updated.is_empty() { &self.created } else { &self.updated }
    }
}

/// The listed mods matching every word of `query` (name, author, code, mod type), in `sort` order.
pub fn view<'a>(l: &'a Listing, query: &str, sort: Sort) -> Vec<&'a Listed> {
    let q = query.to_lowercase();
    let mut out: Vec<&Listed> = l.mods.iter().filter(|m| {
        if q.trim().is_empty() { return true; }
        let hay = format!("{} {} {} {}", m.name, m.author, m.id, m.mod_type).to_lowercase();
        q.split_whitespace().all(|t| hay.contains(t))
    }).collect();
    match sort {
        Sort::Popular => out.sort_by(|a, b| b.upvotes.cmp(&a.upvotes).then(b.plays.cmp(&a.plays)).then(a.id.cmp(&b.id))),
        Sort::Played => out.sort_by(|a, b| b.plays.cmp(&a.plays).then(b.upvotes.cmp(&a.upvotes)).then(a.id.cmp(&b.id))),
        Sort::Newest => out.sort_by(|a, b| b.created.cmp(&a.created).then(a.id.cmp(&b.id))),
    }
    out
}

/// "1,234".
pub fn count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) { out.push(','); }
        out.push(c);
    }
    out
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", count(n), if n == 1 { one } else { many })
}

/// A row's second line: "by X • 1,234 plays • 56 upvotes • 2026-11-30" (the last update's day).
pub fn summary(m: &Listed) -> String {
    let mut parts = Vec::new();
    if !m.author.is_empty() { parts.push(format!("by {}", m.author)); }
    parts.push(plural(m.plays, "play", "plays"));
    parts.push(plural(m.upvotes, "upvote", "upvotes"));
    if let Some(day) = m.last_update().get(..10) { parts.push(day.to_owned()); }
    parts.join(" \u{2022} ")
}

/// The picked mod's counts: "1,234 plays by 800 players. 300 wins, 40 losses, 20 restarts. 55 upvotes."
pub fn stats_line(m: &Listed) -> String {
    let mut s = plural(m.plays, "play", "plays");
    if m.players > 0 { s.push_str(&format!(" by {}", plural(m.players, "player", "players"))); }
    s.push('.');
    let mut games = Vec::new();
    if m.wins > 0 || m.losses > 0 {
        games.push(plural(m.wins, "win", "wins"));
        games.push(plural(m.losses, "loss", "losses"));
    }
    if m.restarts > 0 { games.push(plural(m.restarts, "restart", "restarts")); }
    if !games.is_empty() { s.push_str(&format!(" {}.", games.join(", "))); }
    s.push_str(&format!(" {}.", plural(m.upvotes, "upvote", "upvotes")));
    let mut acc = Vec::new();
    if m.awesome > 0 { acc.push(format!("Awesome x{}", count(m.awesome))); }
    if m.fun > 0 { acc.push(format!("Fun x{}", count(m.fun))); }
    if !acc.is_empty() { s.push_str(&format!(" Accolades: {}.", acc.join(", "))); }
    s
}

// ---- Package previews: each visible listed mod's package, fetched lazily from the CDN ----
//
// BTD6's browser shows a card's icon and description from the mod's package, which it downloads
// from the CDN as cards come into view. The Community tab does the same: Previews::schedule takes
// the codes on screen plus a short lookahead, keeps at most MAX_IN_FLIGHT requests running, never
// asks for a code again within REFETCH_SECS (the CDN's max-age) and revalidates older copies with
// their ETag. Only what the preview shows is kept, in `<folder>/.preview/<code>.json`.

pub const MAX_IN_FLIGHT: usize = 2;
/// Rows below the visible ones whose packages are fetched ahead.
pub const LOOKAHEAD: usize = 4;
const PREVIEW: &str = ".preview";
/// After a 429 no preview request is made for this long.
const BACKOFF_SECS: u64 = 300;

/// What a package says about itself (from its manifest and patches).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    /// manifest.id: the same for every version of one mod (ModRegistry's key; mod_updates.rs).
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub game_version: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// (kind, count): towers / bloons / rounds / heroes / powers / knowledge touched, operations, rules.
    #[serde(default)]
    pub changes: Vec<(String, u64)>,
    #[serde(default)]
    pub open_source: Option<bool>,
    /// manifest.icon as written (ModIconModel JSON).
    #[serde(default)]
    pub icon: Option<serde_json::Value>,
}
impl Preview {
    /// "Changes 16 towers, 21 bloons and 1 round set (189 edits, 44 rules)."
    pub fn changes_line(&self) -> String {
        let named: Vec<String> = self.changes.iter().filter(|(k, _)| !matches!(k.as_str(), "operations" | "rules")).map(|(k, n)| {
            let one = match k.as_str() { "towers" => "tower", "bloons" => "bloon", "rounds" => "round set", "heroes" => "hero", "powers" => "power", "knowledge" => "knowledge", o => o };
            let many = match k.as_str() { "rounds" => "round sets", "knowledge" => "Monkey Knowledge", o => o };
            plural(*n, one, many)
        }).collect();
        let get = |k: &str| self.changes.iter().find(|(x, _)| x == k).map_or(0, |(_, n)| *n);
        let mut extra = Vec::new();
        if get("operations") > 0 { extra.push(plural(get("operations"), "edit", "edits")); }
        if get("rules") > 0 { extra.push(plural(get("rules"), "rule", "rules")); }
        if named.is_empty() && extra.is_empty() { return String::new(); }
        let list = match named.len() {
            0 => String::new(),
            1 => named[0].clone(),
            n => format!("{} and {}", named[..n - 1].join(", "), named[n - 1]),
        };
        match (list.is_empty(), extra.is_empty()) {
            (false, false) => format!("Changes {list} ({}).", extra.join(", ")),
            (false, true) => format!("Changes {list}."),
            (true, _) => format!("{}.", extra.join(", ")),
        }
    }
}

/// Which kind of entity a root / target / entity type name is.
fn kind_of(type_name: &str) -> Option<&'static str> {
    let t = type_name.to_lowercase();
    [("hero", "heroes"), ("tower", "towers"), ("upgrade", "towers"), ("bloon", "bloons"), ("round", "rounds"), ("power", "powers"), ("knowledge", "knowledge")]
        .into_iter().find(|(n, _)| t.contains(n)).map(|(_, k)| k)
}

/// A ModPackageModel's preview: the manifest's public fields and what its patches and modifier rules
/// touch (distinct roots / selectors per kind; a rule without an entityType targets towers,
/// ModifierResolver.EntityTypeOf).
pub fn preview_of(pkg: &serde_json::Value) -> Preview {
    let m = &pkg["manifest"];
    let mut seen: std::collections::BTreeMap<&'static str, std::collections::HashSet<String>> = Default::default();
    let (mut ops, mut rules) = (0u64, 0u64);
    for b in pkg["patches"].as_array().into_iter().flatten() {
        let root = b["rootType"].as_str().unwrap_or("GameModel");
        let root_kind = kind_of(root);
        for t in b["targets"].as_array().into_iter().flatten() {
            ops += t["operations"].as_array().map_or(0, |o| o.len() as u64);
            let ty = t["type"].as_str().unwrap_or_default();
            let kind = kind_of(ty).or(root_kind);
            let sel = &t["selector"];
            let ident = match (root_kind, b["rootId"].as_str()) {
                (Some(_), Some(id)) if kind == root_kind => id.to_owned(),
                _ => [&sel["equals"], &sel["guid"], &sel["key"]].iter().find_map(|v| v.as_str().map(str::to_owned)).unwrap_or_else(|| ty.to_owned()),
            };
            if let Some(k) = kind { seen.entry(k).or_default().insert(format!("{root}/{ident}")); }
        }
    }
    for b in pkg["modifiers"].as_array().into_iter().flatten() {
        for r in b["rules"].as_array().into_iter().flatten() {
            rules += 1;
            let t = &r["target"];
            if let Some(k) = kind_of(t["entityType"].as_str().unwrap_or("Tower")) {
                seen.entry(k).or_default().insert(format!("{}|{}|{}", b["rootId"], t["filters"], t["exclude"]));
            }
        }
    }
    let mut changes: Vec<(String, u64)> = seen.into_iter().map(|(k, v)| (k.to_owned(), v.len() as u64)).collect();
    if ops > 0 { changes.push(("operations".into(), ops)); }
    if rules > 0 { changes.push(("rules".into(), rules)); }
    let mut tags: Vec<String> = Vec::new();
    for t in m["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str()) {
        let t = text(&serde_json::Value::from(t), 24);
        if !t.is_empty() && !tags.contains(&t) && tags.len() < 12 { tags.push(t); }
    }
    let version = match &m["version"] { serde_json::Value::Number(n) => n.to_string(), v => text(v, 16) };
    Preview {
        id: text(&m["id"], 64),
        name: text(&m["name"], 80),
        description: text(&m["description"], 1000), version, game_version: text(&m["gameVersion"], 16), tags, changes,
        open_source: m["openSource"].as_bool(), icon: m["icon"].is_object().then(|| m["icon"].clone()),
    }
}

/// A preview's cache record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PreviewRecord {
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub fetched: u64,
    /// The CDN has no such mod (404 / 410).
    #[serde(default)]
    pub missing: bool,
    #[serde(default)]
    pub preview: Option<Preview>,
}
pub(crate) fn read_preview(dir: &Path, code: &str) -> Option<PreviewRecord> {
    std::fs::read(dir.join(PREVIEW).join(format!("{code}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok())
}
fn write_preview(dir: &Path, code: &str, r: &PreviewRecord) -> Result<(), String> {
    crate::save_file::write_json(&dir.join(PREVIEW).join(format!("{code}.json")), r).map_err(|e| e.to_string())
}

/// One preview request (`fetch` is https_fetch in the client): a conditional GET when a copy
/// exists. Err only for answers that change nothing (rate limit, server / network errors).
pub fn fetch_preview(dir: &Path, code: &str, now: u64, fetch: impl FnOnce(&str, Option<&str>) -> Result<rrbtd6_coop::codes::Fetched, String>) -> Result<PreviewRecord, String> {
    if !valid_id(code) { return Err("not a mod code".into()); }
    let old = read_preview(dir, code).unwrap_or_default();
    let tag = old.preview.as_ref().and(old.etag.as_deref());
    let r = fetch(&format!("{CDN_MODS}{code}"), tag)?;
    let rec = match r.status {
        200..=299 => {
            let v = decode(&r.body)?;
            PreviewRecord { etag: r.etag, fetched: now, missing: false, preview: Some(preview_of(&v["modPackage"])) }
        }
        304 if old.preview.is_some() => PreviewRecord { etag: r.etag.or(old.etag), fetched: now, ..old },
        404 | 410 => PreviewRecord { etag: None, fetched: now, missing: true, preview: None },
        429 => return Err("429".into()),
        n => return Err(format!("HTTP {n}")),
    };
    write_preview(dir, code, &rec)?;
    Ok(rec)
}

/// The tab's preview loader: memory + disk cache, at most MAX_IN_FLIGHT background requests.
pub struct Previews {
    tx: mpsc::Sender<(String, Result<PreviewRecord, String>)>,
    rx: mpsc::Receiver<(String, Result<PreviewRecord, String>)>,
    known: std::cell::RefCell<std::collections::HashMap<String, PreviewRecord>>,
    pub in_flight: std::collections::HashSet<String>,
    paused_until: u64,
    /// Requests started (tests and the autotest log).
    pub started: usize,
}
impl Default for Previews {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, known: Default::default(), in_flight: Default::default(), paused_until: 0, started: 0 }
    }
}
impl Previews {
    /// The cached preview record of `code` (memory, else disk), if any.
    pub fn record(&self, root: &Path, code: &str) -> Option<PreviewRecord> {
        if let Some(r) = self.known.borrow().get(code) { return Some(r.clone()); }
        let r = read_preview(&folder(root), code)?;
        self.known.borrow_mut().insert(code.to_owned(), r.clone());
        Some(r)
    }
    pub fn get(&self, root: &Path, code: &str) -> Option<Preview> {
        self.record(root, code).and_then(|r| r.preview)
    }
    /// Starts requests for the first due codes of `wanted` (on screen first, then the lookahead).
    pub fn schedule(&mut self, root: &Path, wanted: &[String], now: u64) {
        // (Unit tests never go online.)
        if cfg!(test) { return; }
        self.schedule_with(root, wanted, now, |url, tag| rrbtd6_coop::codes::https_fetch(url, MAX_BLOB, tag, TIMEOUT));
    }
    pub fn schedule_with(&mut self, root: &Path, wanted: &[String], now: u64, fetch: impl Fn(&str, Option<&str>) -> Result<rrbtd6_coop::codes::Fetched, String> + Send + Clone + 'static) {
        if now < self.paused_until { return; }
        let dir = folder(root);
        // Fetch cards with no preview before revalidating previews already visible.
        let mut ordered: Vec<_> = wanted.iter().filter(|code| valid_id(code)).collect();
        ordered.sort_by_cached_key(|code| self.record(root, code).is_some());
        for code in ordered {
            if self.in_flight.len() >= MAX_IN_FLIGHT { break; }
            if self.in_flight.contains(code) || !valid_id(code) { continue; }
            let due = self.record(root, code).is_none_or(|r| now.saturating_sub(r.fetched) >= REFETCH_SECS);
            if !due { continue; }
            self.in_flight.insert(code.clone());
            self.started += 1;
            let (tx, dir, code, fetch) = (self.tx.clone(), dir.clone(), code.clone(), fetch.clone());
            std::thread::spawn(move || {
                let r = fetch_preview(&dir, &code, now, fetch);
                let _ = tx.send((code, r));
            });
        }
    }
    /// Clears cached transient failures and rate-limit pause (called on explicit Refresh).
    pub fn retry_errors(&mut self) {
        self.paused_until = 0;
        self.known.borrow_mut().retain(|_, r| r.preview.is_some() || r.missing);
    }
    /// Finished requests; true when something new can be shown.
    pub fn poll(&mut self, now: u64) -> bool {
        let mut changed = false;
        while let Ok((code, r)) = self.rx.try_recv() {
            self.in_flight.remove(&code);
            match r {
                Ok(rec) => { self.known.borrow_mut().insert(code, rec); changed = true; }
                // Rate limited: no preview requests for a while. Other failures: the code is
                // tried again only after REFETCH_SECS (kept in memory, not on disk).
                Err(e) => {
                    if e == "429" { self.paused_until = now + BACKOFF_SECS; }
                    let mut k = self.known.borrow_mut();
                    let old = k.get(&code).cloned().unwrap_or_default();
                    k.insert(code, PreviewRecord { fetched: now, ..old });
                    changed = true;
                }
            }
        }
        changed
    }
}

/// The list's header: "Indexed 1,234 of 5,678 BTD6 mods (updated 2026-12-02)".
pub fn indexed_line(l: &Listing) -> String {
    let n = l.listed.unwrap_or(l.mods.len() as u64);
    let mut s = match l.total {
        Some(t) => format!("Indexed {} of {} BTD6 community mods", count(n), count(t.max(n))),
        None => format!("{} BTD6 community mods", count(n)),
    };
    if let Some(day) = l.updated.as_deref().and_then(|u| u.get(..10)) { s.push_str(&format!(" (updated {day})")); }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use rrbtd6_coop::codes::Fetched;

    pub(crate) const LISTING: &str = r#"{"community_version":1,"updated":"2026-12-02T10:00:00Z","total":5000,"indexed":4,"mods":[
        {"id":"POPULAR","name":"Popular Mod","author":"Maker","created":"2026-11-01T00:00:00Z","game_version":"58.0","mod_type":"Gameplay","plays":5000,"upvotes":900},
        {"id":"PLAYEDA","name":"Played A Lot","created":"2026-11-15T00:00:00Z","plays":90000,"upvotes":10},
        {"id":"NEWESTM","name":"Brand New","created":"2026-12-01T00:00:00Z","plays":1,"upvotes":1},
        {"id":"POPULAR","name":"Duplicate","plays":1,"upvotes":1},
        {"id":"bad-id!","name":"Bad"},
        {"id":"EMPTYNM","name":"  "},
        {"id":"CTRLNAM","name":"Bell\u0007"}]}"#;

    #[test]
    fn a_recordings_btd6_mod_is_found_by_its_import_source() {
        let mods = std::env::temp_dir().join(format!("rrbtd6_btd6mods_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mods);
        for (dir, source) in [("btd6-a", "/x/mods_btd6_community/ZFVDGSC.json"), ("btd6-b", "/y/ZFVDBAL.json")] {
            std::fs::create_dir_all(mods.join(dir)).unwrap();
            std::fs::write(mods.join(dir).join(".btd6_official.json"), serde_json::json!({"source": source}).to_string()).unwrap();
            std::fs::write(mods.join(dir).join("mod.json"), serde_json::json!({"api_version": 1, "id": dir, "name": dir, "version": "1"}).to_string()).unwrap();
        }
        assert_eq!(imported_manifest(&mods, "ZFVDBAL").unwrap().id, "btd6-b");
        assert_eq!(imported_manifest(&mods, "ZFVDGSC").unwrap().id, "btd6-a");
        assert!(imported_manifest(&mods, "zfvdgsc").is_err());
        assert!(imported_manifest(&mods, "ZFVDGXE").unwrap_err().contains("ZFVDGXE.json"));
        let _ = std::fs::remove_dir_all(&mods);
    }

    #[test]
    fn the_listing_parses_checks_and_sorts() {
        let l = parse_listing(LISTING.as_bytes()).unwrap();
        assert_eq!(l.mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["POPULAR", "PLAYEDA", "NEWESTM"]);
        assert_eq!(l.mods[0].name, "Popular Mod");
        let ids = |v: Vec<&Listed>| v.into_iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(view(&l, "", Sort::Popular)), ["POPULAR", "PLAYEDA", "NEWESTM"]);
        assert_eq!(ids(view(&l, "", Sort::Played)), ["PLAYEDA", "POPULAR", "NEWESTM"]);
        assert_eq!(ids(view(&l, "", Sort::Newest)), ["NEWESTM", "PLAYEDA", "POPULAR"]);
        assert_eq!(ids(view(&l, "maker gameplay", Sort::Popular)), ["POPULAR"]);
        assert_eq!(ids(view(&l, "newestm", Sort::Popular)), ["NEWESTM"]);
        assert_eq!(summary(&l.mods[0]), "by Maker \u{2022} 5,000 plays \u{2022} 900 upvotes \u{2022} 2026-11-01");
        assert_eq!(summary(&l.mods[2]), "1 play \u{2022} 1 upvote \u{2022} 2026-12-01");
        assert_eq!(indexed_line(&l), "Indexed 3 of 5,000 BTD6 community mods (updated 2026-12-02)");
        assert_eq!(count(1_234_567), "1,234,567");
        assert!(parse_listing(br#"{"community_version":2,"mods":[]}"#).is_err());
        assert!(parse_listing(b"<html>").is_err());
    }
    #[test]
    fn the_mods_list_comes_from_the_loaded_chunks() {
        use crate::community_index::{parse_chunk, parse_meta, Kind, Pager};
        let mut p = Pager::default();
        assert!(listing_from(&p, Sort::Popular).is_none(), "loading");
        p.meta = Some(parse_meta(Kind::Mods, br#"{"index":"mods","chunk_size":2,"total":50,"updated":"2026-12-08T00:00:00Z","sorts":{"upvotes":{"count":3,"chunks":2},"newest":{"count":1,"chunks":1}}}"#));
        assert!(listing_from(&p, Sort::Popular).is_none(), "its first chunk is on the way");
        let chunk = |sort: &str, n: usize, ids: &[&str]| {
            let items: Vec<String> = ids.iter().map(|id| format!(r#"{{"id":"{id}","name":"Mod {id}","author":"Example maker","created":"2026-12-01T00:00:00Z","plays":3,"upvotes":9}}"#)).collect();
            format!(r#"{{"index":"mods","sort":"{sort}","n":{n},"items":[{}]}}"#, items.join(","))
        };
        p.insert("upvotes", 0, parse_chunk(Kind::Mods, "upvotes", 0, 2, chunk("upvotes", 0, &["AAAAAAA", "BBBBBBB"]).as_bytes()));
        p.insert("newest", 0, parse_chunk(Kind::Mods, "newest", 0, 2, chunk("newest", 0, &["NEWNEWN"]).as_bytes()));
        let l = listing_from(&p, Sort::Popular).unwrap().unwrap();
        assert_eq!(l.mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["AAAAAAA", "BBBBBBB"]);
        assert_eq!(l.mods[0].author, "Example maker");
        assert_eq!((l.listed, l.mods[0].upvotes, l.mods[0].plays), (Some(3), 9, 3));
        // Found by code though another sort loaded it; the header counts the whole sort.
        assert_eq!(l.find("NEWNEWN").map(|m| m.name.as_str()), Some("Mod NEWNEWN"));
        assert!(view(&l, "", Sort::Popular).iter().all(|m| m.id != "NEWNEWN"));
        assert_eq!(indexed_line(&l), "Indexed 3 of 50 BTD6 community mods (updated 2026-12-08)");
        // A sort whose first chunk failed says why.
        p.insert("plays", 0, Err("offline".into()));
        let mut q = Pager::default();
        q.meta = Some(parse_meta(Kind::Mods, br#"{"index":"mods","chunk_size":2,"sorts":{"plays":{"count":1,"chunks":1}}}"#));
        q.insert("plays", 0, Err("offline".into()));
        assert_eq!(listing_from(&q, Sort::Played), Some(Err("offline".into())));
        let mut r = Pager::default();
        r.meta = Some(Err("no network".into()));
        assert_eq!(listing_from(&r, Sort::Newest), Some(Err("no network".into())));
        assert_eq!(Sort::ALL.map(|s| s.0.key()), ["upvotes", "plays", "newest"]);
    }
    use std::cell::Cell;
    use std::io::Write;

    fn blob(json: &str) -> Vec<u8> {
        use base64::Engine;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(json.as_bytes()).unwrap();
        base64::engine::general_purpose::STANDARD.encode(z.finish().unwrap()).into_bytes()
    }
    const PKG: &str = r#"{"modPackage":{"manifest":{"id":"fast-darts","name":"Fast Darts","version":"3","gameVersion":"58.0","description":"Darts fly faster.","icon":{"background":"Blue","layers":[{"kind":"Sticker"},{"kind":"Text","hidden":true}]}},"patches":[]}}"#;
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rrbtd6-community-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }
    fn ok(body: Vec<u8>, etag: &str) -> Result<Fetched, String> {
        Ok(Fetched { status: 200, etag: Some(etag.into()), body })
    }

    const RICH: &str = r#"{"modPackage":{"manifest":{"name":"Rich","version":4,"gameVersion":"58.0","description":"Line one\nLine two\u0007","tags":["Towers","Towers","Fun"],"openSource":true,
        "icon":{"bg":"g-blue","layers":[{"kind":"Sprite","sprite":"Bloons[Red]"}]}},
        "patches":[{"rootType":"GameModel","targets":[{"type":"BloonModel","selector":{"guid":"g1"},"operations":[{"op":"Set"},{"op":"Mul"}]},
                                                     {"type":"BloonModel","selector":{"guid":"g1"},"operations":[{"op":"Set"}]},
                                                     {"type":"BloonModel","selector":{"guid":"g2"},"operations":[{"op":"Set"}]}]},
                   {"rootType":"RoundSetModel","rootId":"DefaultRoundSet","targets":[{"type":"RoundSetModel","operations":[{"op":"Add"}]}]},
                   {"rootType":"TowerFamilyModel","rootId":"mod_1","targets":[{"type":"TowerModel","operations":[{"op":"Set"}]},{"type":"UpgradeModel","operations":[{"op":"Set"}]}]}],
        "modifiers":[{"rootType":"GameModel","rules":[{"target":{"entityType":"Tower","filters":{"set":"Primary"}}},{"target":{"filters":{"set":"Primary"}}},
                                                     {"target":{"entityType":"Bloon","filters":{"tags":["Moabs"]}}}]}]}}"#;

    #[test]
    fn packages_preview_their_manifest_and_what_they_change() {
        let v: serde_json::Value = serde_json::from_str(RICH).unwrap();
        let p = preview_of(&v["modPackage"]);
        assert_eq!((p.description.as_str(), p.version.as_str(), p.game_version.as_str()), ("Line one\nLine two", "4", "58.0"));
        assert_eq!(p.tags, ["Towers", "Fun"]);
        assert_eq!(p.open_source, Some(true));
        assert_eq!(p.changes, [("bloons".to_owned(), 3), ("rounds".to_owned(), 1), ("towers".to_owned(), 2), ("operations".to_owned(), 7), ("rules".to_owned(), 3)]);
        assert_eq!(p.changes_line(), "Changes 3 bloons, 1 round set and 2 towers (7 edits, 3 rules).");
        assert!(crate::mod_icon::Icon::parse(p.icon.as_ref().unwrap()).is_some());
        assert_eq!(Preview::default().changes_line(), "");
    }

    #[test]
    fn previews_load_lazily_two_at_a_time_and_are_not_refetched_within_20_minutes() {
        let base = temp("previews");
        let root = base.join("local_extracted");
        std::fs::create_dir_all(&root).unwrap();
        let dir = folder(&root);
        let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(String, Option<String>)>::new()));
        let fetcher = |calls: std::sync::Arc<std::sync::Mutex<Vec<(String, Option<String>)>>>, status: u16| move |url: &str, tag: Option<&str>| {
            calls.lock().unwrap().push((url.to_owned(), tag.map(str::to_owned)));
            Ok(Fetched { status, etag: Some("W/\"1\"".into()), body: if status == 200 { blob(RICH) } else { vec![] } })
        };
        let codes: Vec<String> = ["AAAAAAA", "BBBBBBB", "CCCCCCC"].map(str::to_owned).to_vec();
        let mut p = Previews::default();
        let t0 = 10_000_000;
        p.schedule_with(&root, &codes, t0, fetcher(calls.clone(), 200));
        assert_eq!(p.in_flight.len(), MAX_IN_FLIGHT);
        let wait = |p: &mut Previews| { for _ in 0..500 { p.poll(t0); if p.in_flight.is_empty() { return; } std::thread::sleep(Duration::from_millis(5)); } panic!("stuck") };
        wait(&mut p);
        assert_eq!(p.get(&root, "AAAAAAA").unwrap().version, "4");
        assert!(read_preview(&dir, "BBBBBBB").is_some());
        // The third goes next; the first two are not asked again within 20 minutes.
        p.schedule_with(&root, &codes, t0 + 60, fetcher(calls.clone(), 200));
        wait(&mut p);
        assert_eq!(calls.lock().unwrap().len(), 3);
        p.schedule_with(&root, &codes, t0 + REFETCH_SECS - 1, fetcher(calls.clone(), 200));
        assert!(p.in_flight.is_empty());
        // Later: a conditional GET; 304 keeps the preview. A fresh Previews reads the disk cache.
        let mut q = Previews::default();
        assert_eq!(q.get(&root, "CCCCCCC").unwrap().tags, ["Towers", "Fun"]);
        q.schedule_with(&root, &codes[..1], t0 + REFETCH_SECS, fetcher(calls.clone(), 304));
        wait(&mut q);
        assert_eq!(calls.lock().unwrap()[3].1.as_deref(), Some("W/\"1\""));
        assert_eq!(q.get(&root, "AAAAAAA").unwrap().version, "4");
        // 404: shown as unavailable; 429 pauses all preview requests.
        q.schedule_with(&root, &["MISSING".to_owned()], t0, fetcher(calls.clone(), 404));
        wait(&mut q);
        assert!(q.record(&root, "MISSING").unwrap().missing);
        q.schedule_with(&root, &["LIMITED".to_owned()], t0, fetcher(calls.clone(), 429));
        wait(&mut q);
        let n = calls.lock().unwrap().len();
        q.schedule_with(&root, &["OTHERMD".to_owned()], t0 + 10, fetcher(calls.clone(), 200));
        assert_eq!(calls.lock().unwrap().len(), n);
        assert!(q.in_flight.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn codes_and_share_links_read_as_btd6_reads_them() {
        for (text, id) in [("ABCDEFG", "ABCDEFG"), ("  abcDEFG \n", "abcDEFG"), ("https://join.btd6.com/Mod/QWERTYU", "QWERTYU"),
            ("Try my mod! https://join.btd6.com/Mod/QWERTYUextra", "QWERTYU"),
            ("https://join.btd6.com/Map/AAAAAAA https://join.btd6.com/Mod/BBBBBBB", "BBBBBBB")] {
            assert_eq!(parse_code(text).as_deref(), Ok(id), "{text}");
        }
        assert!(parse_code("https://join.btd6.com/Map/ZFVDWEO").unwrap_err().contains("map"));
        assert!(parse_code("https://join.btd6.com/Challenge/ZFVDWEO").unwrap_err().contains("challenge"));
        for bad in ["", "ABCDEF", "ABCDEFGH", "ABC1EFG", "ABC-EFG", "ÄBCDEFG", "../../x", "https://join.btd6.com/Mod/ABC", "https://join.btd6.com/mod/ABCDEFG"] {
            assert!(parse_code(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn content_blobs_decode_base64_zlib_json() {
        let v = decode(&blob(PKG)).unwrap();
        assert_eq!(v["modPackage"]["manifest"]["name"], "Fast Darts");
        // Line-wrapped Base64 still reads (FromBase64Transform skips whitespace).
        let mut wrapped = blob(PKG);
        wrapped.insert(10, b'\n');
        assert!(decode(&wrapped).is_ok());
        assert!(decode(b"not base64 !!").unwrap_err().contains("Base64"));
        assert!(decode(b"aGVsbG8=").unwrap_err().contains("zlib"));
        assert!(decode(&blob("not json")).unwrap_err().contains("JSON"));
        assert!(decode(&blob(r#"{"customMapModel":{},"name":"x"}"#)).unwrap_err().contains("a map"));
        assert!(decode(&blob(r#"{"modPackage":{}}"#)).is_err());
    }

    #[test]
    fn add_downloads_once_then_reuses_and_revalidates_with_the_etag() {
        let dir = temp("cache");
        let calls = Cell::new(0);
        let t0 = 1_000_000;
        // First Add: one GET, no If-None-Match; the plain JSON and the ETag are kept.
        let r = add_with(&dir, "ABCDEFG", t0, |url, tag| { calls.set(calls.get() + 1); assert_eq!(url, format!("{CDN_MODS}ABCDEFG")); assert_eq!(tag, None); ok(blob(PKG), "W/\"v1\"") });
        assert_eq!(r, Ok(Outcome::Downloaded));
        let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("ABCDEFG.json")).unwrap()).unwrap();
        assert_eq!(saved["modPackage"]["manifest"]["id"], "fast-darts");
        assert_eq!(read_state(&dir, "ABCDEFG").etag.as_deref(), Some("W/\"v1\""));
        // Within 20 minutes: no request at all.
        let r = add_with(&dir, "ABCDEFG", t0 + REFETCH_SECS - 1, |_, _| -> Result<Fetched, String> { panic!("no request within 20 minutes") });
        assert_eq!(r, Ok(Outcome::Recent(REFETCH_SECS - 1)));
        // After: a conditional GET; 304 keeps the copy.
        let r = add_with(&dir, "ABCDEFG", t0 + REFETCH_SECS, |_, tag| { calls.set(calls.get() + 1); assert_eq!(tag, Some("W/\"v1\"")); Ok(Fetched { status: 304, etag: None, body: vec![] }) });
        assert_eq!(r, Ok(Outcome::Unchanged));
        assert_eq!(read_state(&dir, "ABCDEFG").fetched, t0 + REFETCH_SECS);
        assert_eq!(calls.get(), 2);
        let listed = list_in(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!((listed[0].name.as_str(), listed[0].version.as_str(), listed[0].icon_layers), ("Fast Darts", "3", 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn list_in(dir: &Path) -> Vec<Info> {
        // (list() takes the install's local_extracted: its parent holds mods_btd6_community.)
        let base = temp("list");
        std::fs::create_dir_all(base.join("local_extracted")).unwrap();
        let link = base.join(FOLDER);
        std::fs::create_dir_all(&link).unwrap();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_file() { std::fs::copy(e.path(), link.join(e.file_name())).unwrap(); }
        }
        let out = list(&base.join("local_extracted"));
        let _ = std::fs::remove_dir_all(&base);
        out
    }

    #[test]
    fn missing_codes_network_errors_and_bad_data_are_reported_and_cached_sensibly() {
        let dir = temp("errors");
        let t0 = 5_000_000;
        let e = add_with(&dir, "NOSUCHM", t0, |_, _| Ok(Fetched { status: 404, etag: None, body: vec![] })).unwrap_err();
        assert!(e.contains("No BTD6 mod has the code NOSUCHM"), "{e}");
        // The 404 is remembered for 20 minutes: no second request.
        let e = add_with(&dir, "NOSUCHM", t0 + 60, |_, _| -> Result<Fetched, String> { panic!("cached 404") }).unwrap_err();
        assert!(e.contains("checked"), "{e}");
        assert!(!dir.join("NOSUCHM.json").exists());
        // A network error isn't cached (the next click may try again) and changes nothing.
        let e = add_with(&dir, "OFFLINE", t0, |_, _| Err("unreachable".into())).unwrap_err();
        assert!(e.contains("Couldn't reach"), "{e}");
        assert_eq!(read_state(&dir, "OFFLINE"), State::default());
        // Bad data: nothing written.
        let e = add_with(&dir, "GARBAGE", t0, |_, _| ok(b"<html>".to_vec(), "x")).unwrap_err();
        assert!(e.contains("Base64"), "{e}");
        assert!(!dir.join("GARBAGE.json").exists());
        assert!(add_with(&dir, "SLOWDWN", t0, |_, _| Ok(Fetched { status: 429, etag: None, body: vec![] })).unwrap_err().contains("slow down"));
        assert!(add_with(&dir, "ABC", t0, |_, _| -> Result<Fetched, String> { panic!("never requested") }).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_deletes_the_download_and_its_imported_mod_and_report_line() {
        let base = temp("remove");
        let root = base.join("local_extracted");
        std::fs::create_dir_all(&root).unwrap();
        let dir = folder(&root);
        add_with(&dir, "ABCDEFG", 1, |_, _| ok(blob(PKG), "e")).unwrap();
        add_with(&dir, "KEEPMEE", 1, |_, _| ok(blob(PKG), "e")).unwrap();
        // What official_mods.py writes for it: mods/btd6-<id> with a marker naming the source.
        let mods = crate::modding::directory(&root);
        for (folder_name, code) in [("btd6-fast-darts", "ABCDEFG"), ("btd6-fast-darts-1234", "KEEPMEE")] {
            std::fs::create_dir_all(mods.join(folder_name)).unwrap();
            std::fs::write(mods.join(folder_name).join(".btd6_official.json"), serde_json::json!({"source": dir.join(format!("{code}.json")).to_string_lossy(), "sha256": "x", "data": "y"}).to_string()).unwrap();
        }
        std::fs::write(mods.join(".btd6_official_import.json"), serde_json::json!({"imported": [{"id": "btd6-fast-darts", "source": dir.join("ABCDEFG.json").to_string_lossy()}], "skipped": []}).to_string()).unwrap();
        assert_eq!(import_state(&root, "ABCDEFG"), Import::Imported("btd6-fast-darts".into()));
        assert_eq!(remove(&root, "ABCDEFG").unwrap(), vec!["btd6-fast-darts".to_owned()]);
        assert!(!dir.join("ABCDEFG.json").exists() && !mods.join("btd6-fast-darts").exists());
        assert_eq!(read_state(&dir, "ABCDEFG"), State::default());
        assert!(mods.join("btd6-fast-darts-1234").exists());
        assert_eq!(import_state(&root, "ABCDEFG"), Import::Pending);
        let report: serde_json::Value = serde_json::from_slice(&std::fs::read(mods.join(".btd6_official_import.json")).unwrap()).unwrap();
        assert_eq!(report["imported"].as_array().unwrap().len(), 0);
        // A skipped import shows its reasons.
        std::fs::write(mods.join(".btd6_official_import.json"), serde_json::json!({"imported": [], "skipped": [{"source": dir.join("KEEPMEE.json").to_string_lossy(), "name": "Fast Darts", "why": ["retyped nodes aren't supported yet"]}]}).to_string()).unwrap();
        std::fs::remove_dir_all(mods.join("btd6-fast-darts-1234")).unwrap();
        assert_eq!(import_state(&root, "KEEPMEE"), Import::Skipped(vec!["retyped nodes aren't supported yet".into()]));
        assert!(has_files(&root));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn retry_errors_clears_transient_failures_but_keeps_404s() {
        let base = temp("retry_errors");
        let root = base.join("local_extracted");
        std::fs::create_dir_all(&root).unwrap();
        let mut p = Previews::default();
        p.paused_until = 9_999_999;
        p.known.borrow_mut().insert("MISS404".into(), PreviewRecord { etag: None, fetched: 10, missing: true, preview: None });
        p.known.borrow_mut().insert("TRANSNT".into(), PreviewRecord { etag: None, fetched: 10, missing: false, preview: None });
        p.known.borrow_mut().insert("HAVEONE".into(), PreviewRecord { etag: None, fetched: 10, missing: false, preview: Some(Preview::default()) });
        p.retry_errors();
        assert_eq!(p.paused_until, 0);
        assert!(p.record(&root, "MISS404").is_some());
        assert!(p.record(&root, "HAVEONE").is_some());
        assert!(p.record(&root, "TRANSNT").is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_damaged_download_state_or_preview_is_a_fresh_start_not_a_crash() {
        use crate::save_file::tests::{folder, DAMAGE};
        let dir = folder("community-state");
        for damage in DAMAGE {
            std::fs::create_dir_all(dir.join(STATE)).unwrap();
            std::fs::create_dir_all(dir.join(PREVIEW)).unwrap();
            std::fs::write(dir.join(STATE).join("ABCDEFG.json"), damage).unwrap();
            std::fs::write(dir.join(PREVIEW).join("ABCDEFG.json"), damage).unwrap();
            let state = read_state(&dir, "ABCDEFG");
            assert!(state.etag.is_none() && state.fetched == 0 && !state.missing);
            assert!(read_preview(&dir, "ABCDEFG").is_none());
        }
        write_state(&dir, "ABCDEFG", &State { etag: Some("e1".into()), fetched: 5, missing: false }).unwrap();
        assert_eq!(read_state(&dir, "ABCDEFG").etag.as_deref(), Some("e1"));
        assert_eq!(std::fs::read_dir(dir.join(STATE)).unwrap().count(), 1, "no temporary file left");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

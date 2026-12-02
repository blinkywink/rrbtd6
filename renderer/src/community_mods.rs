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
const MAX_BLOB: u64 = 4 * 1024 * 1024;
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

/// The content id a typed code or share link stands for, as BTD6 reads it (see the module notes).
pub fn parse_code(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Type or paste a BTD6 mod code first.".into());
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
        return if t == "Mod" { Ok(id) } else { Err(format!("That's a link to a BTD6 {}, not a mod.", t.to_lowercase())) };
    }
    if valid_id(text) {
        return Ok(text.to_owned());
    }
    Err("A BTD6 mod code is 7 letters, like ABCDEFG (or paste its join.btd6.com/Mod link).".into())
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
    /// The Icon Studio icon's visible layers (not drawn yet: docs/DEVIATIONS.md).
    pub icon_layers: usize,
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
            version: text(&m["version"], 32), game_version: text(&m["gameVersion"], 32), description: text(&m["description"], 1024),
            icon_layers: layers, fetched: read_state(&dir, &code).fetched, path: e.path(), code,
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
    let d = dir.join(STATE);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join(format!("{code}.json")), serde_json::to_vec(s).unwrap_or_default()).map_err(|e| e.to_string())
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
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let tmp = dir.join(format!("{code}.json.tmp"));
            std::fs::write(&tmp, serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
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

// ---- The browsable list: community.json in the mods catalogue repo ----
//
// tools/assets/index_community_mods.py (run by the maintainer, signed in with their own BTD6
// linking code) pages through BTD6's Mods search and --publish writes community.json into the
// rusttd6-mods catalogue: public listing fields only (code, name, author name if the listing had
// one, created, BTD6 version, mod type, plays, upvotes) plus how many of the search's total were
// indexed. Players only download that file (one GET when the tab first opens); Add then fetches
// the mod from NK's CDN as above.

pub const LISTING_URL: &str = "https://raw.githubusercontent.com/blinkywink/rusttd6-mods/main/community.json";
const MAX_LISTING: u64 = 4 * 1024 * 1024;
const MAX_LISTED: usize = 20_000;

#[derive(Clone, Debug, Deserialize, PartialEq)]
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
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Listing {
    pub community_version: u32,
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
            && plain(&m.game_version, 16) && plain(&m.mod_type, 16)
    });
    let mut seen = std::collections::HashSet::new();
    l.mods.retain(|m| seen.insert(m.id.clone()));
    l.mods.truncate(MAX_LISTED);
    Ok(l)
}

/// The list's orders (the tab's sort buttons): most upvoted first by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Popular,
    Played,
    Newest,
}
impl Sort {
    pub const ALL: [(Sort, &'static str, &'static str); 3] = [(Sort::Popular, "SortPopular", "Most upvoted"), (Sort::Played, "SortPlayed", "Most played"), (Sort::Newest, "SortNewest", "Newest")];
}

/// The listed mods matching every word of `query` (name, author, code, mod type), in `sort` order.
pub fn view<'a>(l: &'a Listing, query: &str, sort: Sort) -> Vec<&'a Listed> {
    let q = query.to_lowercase();
    let mut out: Vec<&Listed> = l.mods.iter().filter(|m| {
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
        if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    out
}

/// A row's second line: "by X • 1,234 plays • 56 upvotes • 2026-11-30".
pub fn summary(m: &Listed) -> String {
    let mut parts = Vec::new();
    if !m.author.is_empty() { parts.push(format!("by {}", m.author)); }
    parts.push(format!("{} play{}", count(m.plays), if m.plays == 1 { "" } else { "s" }));
    parts.push(format!("{} upvote{}", count(m.upvotes), if m.upvotes == 1 { "" } else { "s" }));
    if let Some(day) = m.created.get(..10) { parts.push(day.to_owned()); }
    parts.join(" \u{2022} ")
}

/// The list's header: "Indexed 1,234 of 5,678 BTD6 mods (updated 2026-12-02)".
pub fn indexed_line(l: &Listing) -> String {
    let mut s = match l.total {
        Some(t) => format!("Indexed {} of {} BTD6 community mods", count(l.mods.len() as u64), count(t.max(l.mods.len() as u64))),
        None => format!("{} BTD6 community mods", count(l.mods.len() as u64)),
    };
    if let Some(day) = l.updated.as_deref().and_then(|u| u.get(..10)) { s.push_str(&format!(" (updated {day})")); }
    s
}

/// Downloads community.json in the background (one GET; only when the Community tab opens).
pub struct ListingFetch {
    tx: mpsc::Sender<Result<Listing, String>>,
    rx: mpsc::Receiver<Result<Listing, String>>,
    pub busy: bool,
}
impl Default for ListingFetch {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, busy: false }
    }
}
impl ListingFetch {
    pub fn fetch(&mut self) {
        // (Unit tests never go online.)
        if self.busy || cfg!(test) { return; }
        self.busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rrbtd6_coop::codes::https_get(LISTING_URL, MAX_LISTING).and_then(|b| parse_listing(&b)));
        });
    }
    pub fn poll(&mut self) -> Option<Result<Listing, String>> {
        let r = self.rx.try_recv().ok()?;
        self.busy = false;
        Some(r)
    }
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
}

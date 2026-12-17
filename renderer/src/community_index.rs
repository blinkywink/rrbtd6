//! The community browser's chunked lists (mods and challenges) and community challenges by code
//! (docs/dev/COMMUNITY_MODS.md, "Challenges, per-sort lists and chunked files").
//!
//! The indexer (tools/assets/index_community_mods.py) publishes, on the catalogue repo's
//! `community` branch, `<index>/meta.json` (`sorts: {sort: {count, chunks}}`, `chunk_size`, `total`,
//! `updated`) and `<index>/<sort>/<n>.json` (`{"index","sort","n","items":[...]}`, `chunk_size`
//! minimal records each: id, name, (map,) created, plays, upvotes) for the sorts newest, plays and
//! upvotes. The client never downloads a whole index: `Loader` asks for meta.json, then for the
//! next chunk of the sort shown only when the player pages or scrolls near the end of what is
//! loaded, one request at a time.
//!
//! A challenge's rules are not in the index: they come live from Ninja Kiwi's public Open Data API,
//! `https://data.ninjakiwi.com/btd6/challenges/challenge/<code>` (`{"success", "error", "body"}`;
//! body = the DailyChallengeModel's public fields: map, mode, difficulty, startingCash, lives,
//! maxLives, startRound, endRound, maxTowers, maxParagons, _towers, _bloonModifiers, ...). Asked for
//! only when the player opens or plays a challenge (never for a list), at most one request at a
//! time and never two within MIN_GAP_SECS; each answer is kept in
//! `<install>/community_challenges/<code>.json` and reused (and used offline). There are no daily
//! challenges in RustTD6 (DEVIATIONS.md).
use crate::community_mods::{now, MIN_GAP_SECS, REFETCH_SECS};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The indexer's branch of the catalogue repo.
pub const BRANCH_URL: &str = "https://raw.githubusercontent.com/blinkywink/rusttd6-mods/community/";
/// Ninja Kiwi's Open Data: one community challenge by its code.
pub const NK_CHALLENGE: &str = "https://data.ninjakiwi.com/btd6/challenges/challenge/";
pub(crate) const MAX_META: u64 = 64 * 1024;
pub(crate) const MAX_CHUNK: u64 = 512 * 1024;
const MAX_CHALLENGE: u64 = 1024 * 1024;
const MAX_CHUNKS: usize = 1000;
/// Between two chunk requests (GitHub's raw host, not NK's; still never a burst).
const CHUNK_GAP: Duration = Duration::from_millis(400);
const TIMEOUT: Duration = Duration::from_secs(20);
/// `<install>/community_challenges` (beside mods/ and mods_btd6_community/).
pub const CHALLENGE_FOLDER: &str = "community_challenges";

/// The sorts the indexer publishes: (file key, the browser's label).
pub const SORTS: [(&str, &str); 3] = [("newest", "Newest"), ("plays", "Most played"), ("upvotes", "Most upvoted")];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Mods,
    Challenges,
    Maps,
}
impl Kind {
    pub fn dir(self) -> &'static str {
        match self {
            Kind::Mods => "mods",
            Kind::Challenges => "challenges",
            Kind::Maps => "maps",
        }
    }
    /// The indexer's id checks (CODE_RE / CHALLENGE_ID_RE).
    pub fn valid_id(self, s: &str) -> bool {
        match self {
            Kind::Mods => s.len() == 7 && s.bytes().all(|b| b.is_ascii_alphabetic()),
            Kind::Challenges => (4..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
            Kind::Maps => (4..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()),
        }
    }
}

/// One listed mod or challenge (the indexer's minimal record).
#[derive(Clone, Debug, Default, Deserialize, serde::Serialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// A display name, distinct from the profile URL.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// Public profile URL when supplied by the index.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub creator: String,
    /// The challenge's map id (BTD6's: "Tutorial", "Logs"); empty for mods.
    #[serde(default)]
    pub map: String,
    /// UTC ISO-8601.
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub plays: u64,
    #[serde(default)]
    pub upvotes: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SortMeta {
    pub count: usize,
    pub chunks: usize,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Meta {
    pub index: String,
    #[serde(default)]
    pub updated: Option<String>,
    #[serde(default)]
    pub total: Option<u64>,
    pub chunk_size: usize,
    pub sorts: BTreeMap<String, SortMeta>,
}

fn plain(s: &str, n: usize) -> bool {
    s.chars().count() <= n && !s.chars().any(char::is_control)
}

/// `<index>/meta.json`, checked against what this client reads.
pub fn parse_meta(kind: Kind, bytes: &[u8]) -> Result<Meta, String> {
    if bytes.len() as u64 > MAX_META {
        return Err("the list's index is too big".into());
    }
    let m: Meta = serde_json::from_slice(bytes).map_err(|e| format!("the list's index isn't valid ({e})"))?;
    if m.index != kind.dir() {
        return Err(format!("the list's index is for {}, not {}", m.index, kind.dir()));
    }
    if m.chunk_size == 0 || m.chunk_size > 1000 {
        return Err("the list's index has a bad chunk size".into());
    }
    for (k, s) in &m.sorts {
        if s.chunks > MAX_CHUNKS || s.count > s.chunks * m.chunk_size || s.count + m.chunk_size <= s.chunks * m.chunk_size && s.chunks > 0 {
            return Err(format!("the list's index has bad counts for {k}"));
        }
    }
    Ok(m)
}

#[derive(Deserialize)]
struct ChunkFile {
    index: String,
    sort: String,
    n: usize,
    items: Vec<Item>,
}

/// `<index>/<sort>/<n>.json`: it must be the chunk asked for; entries with a bad id, name or field
/// are left out.
pub fn parse_chunk(kind: Kind, sort: &str, n: usize, chunk_size: usize, bytes: &[u8]) -> Result<Vec<Item>, String> {
    if bytes.len() as u64 > MAX_CHUNK {
        return Err("a list chunk is too big".into());
    }
    let c: ChunkFile = serde_json::from_slice(bytes).map_err(|e| format!("a list chunk isn't valid ({e})"))?;
    if c.index != kind.dir() || c.sort != sort || c.n != n {
        return Err("a list chunk isn't the one asked for (the list is being updated; try Refresh)".into());
    }
    let mut items = c.items;
    items.retain(|m| kind.valid_id(&m.id) && !m.name.trim().is_empty() && plain(&m.name, 80) && plain(&m.author, 64) && plain(&m.map, 40) && plain(&m.created, 32));
    items.truncate(chunk_size);
    Ok(items)
}

/// What is loaded of one index: its meta and the chunks fetched so far, per sort.
#[derive(Default)]
pub struct Pager {
    pub meta: Option<Result<Meta, String>>,
    chunks: HashMap<(String, usize), Vec<Item>>,
    failed: HashMap<(String, usize), String>,
}
impl Pager {
    fn chunk_size(&self) -> usize {
        match &self.meta {
            Some(Ok(m)) => m.chunk_size,
            _ => 96,
        }
    }
    /// How many entries the sort has (meta), 0 before meta.json arrives.
    pub fn count(&self, sort: &str) -> usize {
        match &self.meta {
            Some(Ok(m)) => m.sorts.get(sort).map_or(0, |s| s.count),
            _ => 0,
        }
    }
    fn chunks_of(&self, sort: &str) -> usize {
        match &self.meta {
            Some(Ok(m)) => m.sorts.get(sort).map_or(0, |s| s.chunks),
            _ => 0,
        }
    }
    /// The sort's rows loaded so far, in order: its chunks from the first up to the first missing one.
    pub fn rows(&self, sort: &str) -> Vec<&Item> {
        let mut out = Vec::new();
        for n in 0..self.chunks_of(sort) {
            match self.chunks.get(&(sort.to_owned(), n)) {
                Some(items) => out.extend(items.iter()),
                None => break,
            }
        }
        out
    }
    /// The chunk to fetch so that the first `want` rows of `sort` are loaded, if any (none after a
    /// failure until Refresh).
    pub fn next_chunk(&self, sort: &str, want: usize) -> Option<usize> {
        let cs = self.chunk_size();
        let chunks = self.chunks_of(sort);
        let want = want.min(self.count(sort));
        (0..chunks).take_while(|n| n * cs < want).find(|n| !self.chunks.contains_key(&(sort.to_owned(), *n)))
            .filter(|n| !self.failed.contains_key(&(sort.to_owned(), *n)))
    }
    /// Why the sort can't load further: meta.json's error, or the next chunk's.
    pub fn error(&self, sort: &str) -> Option<String> {
        match &self.meta {
            Some(Err(e)) => return Some(e.clone()),
            None => return None,
            _ => {}
        }
        let next = (0..self.chunks_of(sort)).find(|n| !self.chunks.contains_key(&(sort.to_owned(), *n)))?;
        self.failed.get(&(sort.to_owned(), next)).cloned()
    }
    /// Whether the rows up to `want` are still to come (asked for, not failed).
    pub fn pending(&self, sort: &str, want: usize) -> bool {
        match &self.meta {
            None => true,
            Some(Err(_)) => false,
            Some(Ok(_)) => self.rows(sort).len() < want.min(self.count(sort)) && self.error(sort).is_none(),
        }
    }
    /// Any loaded entry with this id (whatever sort it came in).
    pub fn find(&self, id: &str) -> Option<&Item> {
        self.chunks.values().flatten().find(|m| m.id == id)
    }
    pub fn insert(&mut self, sort: &str, n: usize, r: Result<Vec<Item>, String>) {
        let key = (sort.to_owned(), n);
        match r {
            Ok(items) => {
                self.failed.remove(&key);
                self.chunks.insert(key, items);
            }
            Err(e) => {
                self.failed.insert(key, e);
            }
        }
    }
}

enum Answer {
    Meta(Result<Meta, String>),
    Chunk(String, usize, Result<Vec<Item>, String>),
}

// Reopening the browser should not need another network round trip. Keep just the
// first chunk of each sort, paired with the metadata used to validate it.
struct FirstPages {
    fetched: Instant,
    meta: Meta,
    rows: HashMap<String, Vec<Item>>,
}

fn first_pages() -> std::sync::MutexGuard<'static, HashMap<Kind, FirstPages>> {
    static CACHE: std::sync::LazyLock<std::sync::Mutex<HashMap<Kind, FirstPages>>> =
        std::sync::LazyLock::new(Default::default);
    CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Fetches an index's meta.json and chunks in the background, one request at a time.
pub struct Loader {
    pub kind: Kind,
    pub pager: Pager,
    tx: mpsc::Sender<Answer>,
    rx: mpsc::Receiver<Answer>,
    busy: bool,
    last: Option<Instant>,

}
impl Default for Loader {
    fn default() -> Self {
        Self::new(Kind::Mods)
    }
}
impl Loader {
    pub fn new(kind: Kind) -> Self {
        let (tx, rx) = mpsc::channel();
        let mut pager = Pager::default();
        if let Some(page) = first_pages().get(&kind).filter(|p| p.fetched.elapsed() < Duration::from_secs(600)) {
            pager.meta = Some(Ok(page.meta.clone()));
            for (sort, items) in &page.rows {
                pager.insert(sort, 0, Ok(items.clone()));
            }
        }
        Self { kind, pager, tx, rx, busy: false, last: None }
    }
    /// Asks for what showing the first `want` rows of `sort` needs: meta.json first, then the next
    /// missing chunk. At most one request runs; call it again after `poll`.
    pub fn ensure(&mut self, sort: &str, want: usize) {
        // (Unit tests never go online.)
        if self.busy || cfg!(test) || self.last.is_some_and(|t| t.elapsed() < CHUNK_GAP) {
            return;
        }
        let kind = self.kind;
        let base = format!("{BRANCH_URL}{}/", kind.dir());
        let tx = self.tx.clone();
        if self.pager.meta.is_none() {
            self.start();
            std::thread::spawn(move || {
                let r = rrbtd6_coop::codes::https_get(&format!("{base}meta.json"), MAX_META).map_err(offline).and_then(|b| parse_meta(kind, &b));
                let _ = tx.send(Answer::Meta(r));
            });
            return;
        }
        let Some(n) = self.pager.next_chunk(sort, want) else { return };
        let cs = self.pager.chunk_size();
        let sort = sort.to_owned();
        self.start();
        std::thread::spawn(move || {
            let r = rrbtd6_coop::codes::https_get(&format!("{base}{sort}/{n}.json"), MAX_CHUNK).map_err(offline).and_then(|b| parse_chunk(kind, &sort, n, cs, &b));
            let _ = tx.send(Answer::Chunk(sort, n, r));
        });
    }
    fn start(&mut self) {
        self.busy = true;
        self.last = Some(Instant::now());
    }
    /// Applies a finished request; true when something changed.
    pub fn poll(&mut self) -> bool {
        let Ok(a) = self.rx.try_recv() else { return false };
        self.busy = false;
        match a {
            Answer::Meta(r) => {
                if let Ok(meta) = &r {
                    first_pages().insert(self.kind, FirstPages {
                        fetched: Instant::now(), meta: meta.clone(), rows: HashMap::new(),
                    });
                }
                self.pager.meta = Some(r);
            }
            Answer::Chunk(sort, n, r) => {
                if let (0, Ok(items), Some(page)) = (n, &r, first_pages().get_mut(&self.kind)) {
                    if self.pager.meta.as_ref().and_then(|m| m.as_ref().ok()) == Some(&page.meta) {
                        page.rows.insert(sort.clone(), items.clone());
                    }
                }
                self.pager.insert(&sort, n, r);
            }
        }
        true
    }
    /// Refresh: forget everything (the indexer rewrites the lists every run) and start again.
    pub fn refresh(&mut self) {
        self.pager = Pager::default();
        first_pages().remove(&self.kind);
        // Outstanding workers still hold the old sender. A late response must
        // never replace the new list or mark its current request idle.
        (self.tx, self.rx) = mpsc::channel();
        self.busy = false;
        self.last = None;
    }
    /// After a failure: try again (Refresh, or opening the tab again).
    pub fn retry(&mut self) {
        if matches!(self.pager.meta, Some(Err(_))) {
            self.pager.meta = None;
        }
        self.pager.failed.clear();
    }
}

/// A network error as the browser words it.
fn offline(e: String) -> String {
    format!("couldn't reach the community list ({e}); check your internet connection")
}

/// "Indexed 5,000 of 10,000 BTD6 community challenges (updated 2026-12-08)".
#[cfg(test)]
pub fn indexed_line(p: &Pager, kind: Kind, sort: &str) -> String {
    let what = match kind {
        Kind::Mods => "mods",
        Kind::Challenges => "challenges",
        Kind::Maps => "maps",
    };
    let Some(Ok(m)) = &p.meta else { return String::new() };
    let n = p.count(sort) as u64;
    let mut s = match m.total {
        Some(t) => format!("Indexed {} of {} BTD6 community {what}", crate::community_mods::count(n), crate::community_mods::count(t.max(n))),
        None => format!("{} BTD6 community {what}", crate::community_mods::count(n)),
    };
    if let Some(day) = m.updated.as_deref().and_then(|u| u.get(..10)) {
        s.push_str(&format!(" (updated {day})"));
    }
    s
}

// ---- Community challenges by code: data.ninjakiwi.com, cached ----

pub fn challenge_folder(root: &Path) -> PathBuf {
    if std::env::var_os("RRBTD6_AUTOTEST").is_some() {
        if let Some(d) = std::env::var_os("RRBTD6_CHALLENGE_DIR") {
            return PathBuf::from(d);
        }
    }
    root.parent().unwrap_or(root).join(CHALLENGE_FOLDER)
}

/// The Open Data answer: its body, or the API's own error.
pub fn parse_challenge(bytes: &[u8]) -> Result<serde_json::Value, String> {
    if bytes.len() as u64 > MAX_CHALLENGE {
        return Err("Ninja Kiwi's answer is too big.".into());
    }
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| "Ninja Kiwi's answer isn't valid JSON.".to_owned())?;
    if v["success"].as_bool() != Some(true) {
        let e = v["error"].as_str().unwrap_or("unknown error");
        return Err(format!("Ninja Kiwi has no challenge with that code ({}).", e.chars().take(80).collect::<String>()));
    }
    let body = v["body"].clone();
    if !body.is_object() || !body["map"].is_string() {
        return Err("Ninja Kiwi's answer has no challenge in it.".into());
    }
    Ok(body)
}

#[derive(serde::Serialize, Deserialize)]
struct Cached {
    fetched: u64,
    body: serde_json::Value,
}

/// A challenge kept from an earlier answer, and when it was fetched.
pub fn cached(dir: &Path, code: &str) -> Option<(serde_json::Value, u64)> {
    if !Kind::Challenges.valid_id(code) {
        return None;
    }
    let c: Cached = serde_json::from_slice(&std::fs::read(dir.join(format!("{code}.json"))).ok()?).ok()?;
    c.body.is_object().then_some((c.body, c.fetched))
}

/// The codes kept (the challenges opened before), newest first.
pub fn cached_codes(dir: &Path) -> Vec<String> {
    let mut out: Vec<(u64, String)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let code = name.strip_suffix(".json")?.to_owned();
        cached(dir, &code).map(|(_, t)| (t, code))
    }).collect();
    out.sort_by(|a, b| b.cmp(a));
    out.into_iter().map(|(_, c)| c).collect()
}

/// One challenge: the kept copy while it is under REFETCH_SECS old, else one GET (the kept copy
/// still answers when that fails: offline, or NK busy).
pub fn fetch_challenge_with(dir: &Path, code: &str, now: u64, fetch: impl FnOnce(&str) -> Result<rrbtd6_coop::codes::Fetched, String>) -> Result<serde_json::Value, String> {
    if !Kind::Challenges.valid_id(code) {
        return Err("A BTD6 challenge code is 7 letters.".into());
    }
    let kept = cached(dir, code);
    if let Some((body, t)) = &kept {
        if now.saturating_sub(*t) < REFETCH_SECS {
            return Ok(body.clone());
        }
    }
    let got = fetch(&format!("{NK_CHALLENGE}{code}")).map_err(|e| format!("Couldn't reach Ninja Kiwi's server ({e}). Check your internet connection."))
        .and_then(|r| match r.status {
            200..=299 => parse_challenge(&r.body),
            404 | 410 => Err(format!("No BTD6 challenge has the code {code}. Codes are 7 letters and case-sensitive; it may also have been deleted by its maker.")),
            429 => Err("Ninja Kiwi's server asked to slow down. Wait a few minutes and try again.".into()),
            n => match parse_challenge(&r.body) {
                Err(e) if n == 400 => Err(e),
                _ => Err(format!("Ninja Kiwi's server answered {n}. Try again later.")),
            },
        });
    match got {
        Ok(body) => {
            let _ = std::fs::create_dir_all(dir);
            let tmp = dir.join(format!("{code}.json.tmp"));
            if std::fs::write(&tmp, serde_json::to_vec(&Cached { fetched: now, body: body.clone() }).unwrap_or_default()).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join(format!("{code}.json")));
            }
            Ok(body)
        }
        Err(e) => match kept {
            Some((body, _)) => Ok(body),
            None => Err(e),
        },
    }
}

/// Fetches challenges by code on a background thread: one at a time, never two NK requests
/// within MIN_GAP_SECS (a request asked for sooner waits; a newer one replaces it).
pub struct ChallengeFetch {
    tx: mpsc::Sender<(String, Result<serde_json::Value, String>)>,
    rx: mpsc::Receiver<(String, Result<serde_json::Value, String>)>,
    pub busy: Option<String>,
    pub waiting: Option<String>,
    last: Option<Instant>,
}
impl Default for ChallengeFetch {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, busy: None, waiting: None, last: None }
    }
}
impl ChallengeFetch {
    /// The code asked for (being fetched or waiting its turn).
    pub fn pending(&self) -> Option<&str> {
        self.waiting.as_deref().or(self.busy.as_deref())
    }
    /// Asks for a challenge; a kept recent copy answers at once (no request).
    pub fn request(&mut self, root: &Path, code: &str) -> Option<Result<serde_json::Value, String>> {
        let dir = challenge_folder(root);
        if let Some((body, t)) = cached(&dir, code) {
            if now().saturating_sub(t) < REFETCH_SECS || cfg!(test) {
                return Some(Ok(body));
            }
        }
        if cfg!(test) {
            return Some(Err("offline in tests".into()));
        }
        self.waiting = Some(code.to_owned());
        self.start(root);
        None
    }
    fn start(&mut self, root: &Path) {
        if self.busy.is_some() || self.last.is_some_and(|t| t.elapsed() < Duration::from_secs(MIN_GAP_SECS)) {
            return;
        }
        let Some(code) = self.waiting.take() else { return };
        self.busy = Some(code.clone());
        let dir = challenge_folder(root);
        let tx = self.tx.clone();
        // (The gap counts from each request's start.)
        let code_kept = code.clone();
        self.last = Some(Instant::now());
        let root = root.to_path_buf();
        std::thread::spawn(move || {
            let mut r = fetch_challenge_with(&dir, &code_kept, now(), |url| rrbtd6_coop::codes::https_fetch(url, MAX_CHALLENGE, None, TIMEOUT));
            // Its references (custom_maps.rs): a community custom map, mods.
            if let Ok(body) = &mut r {
                if body["_refs"].as_bool() != Some(true) {
                    std::thread::sleep(Duration::from_secs(1));
                    let maps = dir.parent().unwrap_or(&dir).join(crate::custom_maps::FOLDER);
                    if let Err(e) = crate::custom_maps::resolve_challenge(body, &maps, &code_kept) {
                        let key = if body["map"].as_str() == Some(crate::custom_maps::EDITOR_MAP) { "_custom_map_error" } else { "_refs_error" };
                        body[key] = e.into();
                    }
                }
                challenge_mods(&root, body);
                // (Kept with the challenge, so a cached copy plays the same.)
                let _ = std::fs::write(dir.join(format!("{code_kept}.json")), serde_json::to_vec(&Cached { fetched: now(), body: body.clone() }).unwrap_or_default());
            }
            let _ = tx.send((code_kept, r));
        });
    }
    /// A finished request, and starts a waiting one once the gap has passed.
    pub fn poll(&mut self, root: &Path) -> Option<(String, Result<serde_json::Value, String>)> {
        let got = self.rx.try_recv().ok();
        if got.is_some() {
            self.busy = None;
        }
        if self.waiting.is_some() {
            self.start(root);
        }
        got
    }
}

/// A challenge's mods (`_mods`, its type-3 references): each downloaded if it isn't imported
/// (community_mods, MIN_GAP_SECS apart), the import run, then `_mod_ids` (imported ids, in
/// reference order) and `_mods_error` (those that aren't there). The game fetches them before
/// the run and blocks it with ChallengeNeedsContentX when one didn't download
/// (RuntimeModService.AddNotDownloaded @0x1806135e0, docs/dev/OFFICIAL_MODS.md).
fn challenge_mods(root: &Path, body: &mut serde_json::Value) {
    use crate::community_mods::{import_state, Import};
    let codes: Vec<String> = body["_mods"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    if codes.is_empty() {
        return;
    }
    let dir = crate::community_mods::folder(root);
    let mut failed: Vec<String> = Vec::new();
    let mut fetched = false;
    for code in &codes {
        if matches!(import_state(root, code), Import::Imported(_)) {
            continue;
        }
        std::thread::sleep(Duration::from_secs(if fetched { MIN_GAP_SECS } else { 1 }));
        fetched = true;
        if let Err(e) = crate::community_mods::add_with(&dir, code, now(), |url, tag| rrbtd6_coop::codes::https_fetch(url, crate::community_mods::MAX_BLOB, tag, TIMEOUT)) {
            failed.push(format!("{code} ({e})"));
        }
    }
    if codes.iter().any(|c| import_state(root, c) == Import::Pending) {
        crate::official_mods::refresh_in_background(root);
        let t = Instant::now();
        while crate::official_mods::running() && t.elapsed() < Duration::from_secs(600) {
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    let mut ids = Vec::new();
    for code in &codes {
        match import_state(root, code) {
            Import::Imported(id) => ids.push(id),
            Import::Skipped(why) if !failed.iter().any(|f| f.starts_with(code.as_str())) => failed.push(format!("{code} ({})", why.join("; "))),
            _ if !failed.iter().any(|f| f.starts_with(code.as_str())) => failed.push(format!("{code} (not imported)")),
            _ => {}
        }
    }
    body["_mod_ids"] = serde_json::json!(ids);
    if failed.is_empty() {
        body.as_object_mut().map(|o| o.remove("_mods_error"));
    } else {
        body["_mods_error"] = failed.join(", ").into();
    }
}

// ---- A challenge's rules as RustTD6 plays them ----

/// What Play starts: the map (directory key), game.json's mode name and the rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub map: String,
    pub mode: String,
    pub challenge: rrbtd6_coop::Challenge,
    /// The challenge's mods (imported ids, reference order): played instead of the player's own.
    pub mods: Vec<String>,
}

/// The id the challenge's tower list uses for the player's own hero ("any hero": the hero picked).
pub const CHOSEN_HERO: &str = "ChosenPrimaryHero";

/// game.json's mode name for a challenge's difficulty and mode (ModeSelectScreen's buttons).
pub fn mode_name(difficulty: &str, mode: &str) -> Option<String> {
    // (Impoppable and CHIMPS are Hard's modes.)
    let difficulty = if ["Impoppable", "Chimps", "Clicks"].iter().any(|x| x.eq_ignore_ascii_case(difficulty)) { "Hard" } else { difficulty };
    let d = ["Easy", "Medium", "Hard"].iter().position(|x| x.eq_ignore_ascii_case(difficulty))?;
    let mode = if mode.is_empty() { "Standard" } else { mode };
    let modes = crate::frontend::MODE_BUTTONS[d];
    // Only the difficulty's own modes: game.json has a model for each of those, and none for a
    // mix like Medium Deflation (not approximated). Sandbox isn't a challenge mode.
    let mode = if mode.eq_ignore_ascii_case("Chimps") { "Clicks" } else { mode };
    modes.iter().filter(|(button, _)| *button != "Sandbox")
        .find(|(button, name)| button.eq_ignore_ascii_case(mode) || name.eq_ignore_ascii_case(mode) || name.split_once(' ').is_some_and(|(_, m)| m.eq_ignore_ascii_case(mode)))
        .map(|(_, name)| (*name).to_owned())
}

fn percent(v: &serde_json::Value, lo: u32, hi: u32) -> u32 {
    match v.as_f64() {
        Some(x) if x > 0.0 => ((x * 100.0).round() as u32).clamp(lo, hi),
        _ => 100,
    }
}
fn int(v: &serde_json::Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64))
}

/// The Open Data body as RustTD6's challenge rules (rrbtd6_coop::Challenge, the Challenge Editor's
/// fields; game/challenge.rs applies them as DailyChallengeModel does). `maps`: the map ids RustTD6
/// has (ui/mapset.json). Daily-only fields, powers' own counts and the seed have no rule here.
pub fn plan(body: &serde_json::Value, maps: &[String]) -> Result<Planned, String> {
    use rrbtd6_coop::{Challenge, ChallengeTower, REMOVABLE_DISABLED};
    let map_id = body["map"].as_str().unwrap_or("");
    // A community custom map (BaseEditorMap): the map its document references, by code
    // (custom_maps::resolve_challenge set `_custom_map` when the challenge was fetched).
    let custom = (map_id == crate::custom_maps::EDITOR_MAP).then(|| match body["_custom_map"].as_str() {
        Some(code) => Ok(format!("{}{}", crate::custom_maps::KEY_PREFIX, code.to_ascii_lowercase())),
        None => Err(format!("This challenge's custom map couldn't be loaded ({}).", body["_custom_map_error"].as_str().unwrap_or("not downloaded"))),
    }).transpose()?;
    let Some(map) = custom.as_ref().or_else(|| maps.iter().find(|m| m.eq_ignore_ascii_case(map_id))) else {
        return Err(format!("This challenge is on the map \"{map_id}\", which RustTD6 doesn't have."));
    };
    let (difficulty, mode) = (body["difficulty"].as_str().unwrap_or("Medium"), body["mode"].as_str().unwrap_or("Standard"));
    let Some(mode_name) = mode_name(difficulty, mode) else {
        return Err(format!("This challenge is {difficulty} {mode}, a difficulty and mode RustTD6 can't play together yet."));
    };
    let mut c = Challenge::default();
    // startRules: a value below 0 is "not set" (lives / max lives 0 too: the game's default).
    let set = |v: &serde_json::Value, top: i64| int(v).filter(|n| *n >= 0).map_or(-1, |n| n.min(top));
    c.cash = set(&body["startingCash"], 9_999_999);
    c.lives = int(&body["lives"]).filter(|n| *n > 0).map_or(-1, |n| n.min(9_999_999));
    c.max_lives = int(&body["maxLives"]).filter(|n| *n > 0).map_or(-1, |n| n.min(9_999_999));
    c.start_round = int(&body["startRound"]).filter(|n| *n > 0).map_or(-1, |n| n.min(300) as i32);
    c.end_round = int(&body["endRound"]).filter(|n| *n > 0).map_or(-1, |n| n.min(300) as i32);
    if c.end_round > 0 && c.start_round > 0 && c.end_round < c.start_round {
        c.end_round = c.start_round;
    }
    c.max_towers = int(&body["maxTowers"]).filter(|n| *n > 0).map_or(-1, |n| n.min(99) as i32);
    c.max_paragons = int(&body["maxParagons"]).map_or(-1, |n| n.clamp(-1, 99) as i32);
    let m = &body["_bloonModifiers"];
    c.bloon_speed = percent(&m["speedMultiplier"], 5, 500);
    c.moab_speed = percent(&m["moabSpeedMultiplier"], 5, 500);
    c.regrow_rate = percent(&m["regrowRateMultiplier"], 5, 1500);
    c.bloon_health = percent(&m["healthMultipliers"]["bloons"], 10, 2000);
    c.moab_health = percent(&m["healthMultipliers"]["moabs"], 5, 2000);
    c.all_camo = m["allCamo"].as_bool().unwrap_or(false);
    c.all_regen = m["allRegen"].as_bool().unwrap_or(false);
    c.ability_cooldown = percent(&body["abilityCooldownReductionMultiplier"], 5, 500);
    // (removeableCostMultiplier: -1 the default; the editor's top is "Disabled".)
    c.removable_cost = match body["removeableCostMultiplier"].as_f64() {
        Some(x) if x >= 12.0 => REMOVABLE_DISABLED,
        Some(x) if x >= 0.0 => ((x * 100.0).round() as u32).min(REMOVABLE_DISABLED - 1),
        _ => 100,
    };
    c.disable_mk = body["disableMK"].as_bool().unwrap_or(false);
    c.disable_selling = body["disableSelling"].as_bool().unwrap_or(false);
    c.disable_powers = body["disablePowers"].as_bool().unwrap_or(false);
    c.no_continues = body["noContinues"].as_bool().unwrap_or(false);
    if let Some(n) = int(&body["leastCashUsed"]).filter(|n| *n > 0) {
        (c.special, c.special_amount) = (1, n.min(9_999_999));
    } else if let Some(n) = int(&body["leastTiersUsed"]).filter(|n| *n > 0) {
        (c.special, c.special_amount) = (2, n.min(9_999_999));
    }
    // roundSets: "default" is the mode's own; others by name (a name game.json lacks plays the
    // mode's own, as the loader skips it).
    c.round_sets = body["roundSets"].as_array().into_iter().flatten().filter_map(|v| v.as_str())
        .filter(|n| !n.eq_ignore_ascii_case("default") && !n.is_empty() && n.len() <= 64 && n.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
        .take(16).map(str::to_owned).collect();
    // _towers: the ones allowed (max != 0) with their counts and blocked tiers; a tower the list
    // doesn't name isn't available (game/challenge.rs challenge_room).
    if let Some(list) = body["_towers"].as_array() {
        for t in list.iter() {
            let Some(id) = t["tower"].as_str().filter(|id| !id.is_empty() && id.len() <= 64 && id.chars().all(|ch| ch.is_ascii_alphanumeric())) else { continue };
            let max = int(&t["max"]).unwrap_or(-1).clamp(-1, 999) as i32;
            if max == 0 || c.towers.iter().any(|x| x.tower == id) {
                continue;
            }
            let blocked: [u8; 3] = std::array::from_fn(|p| int(&t[format!("path{}NumBlockedTiers", p + 1)]).unwrap_or(0).clamp(0, 5) as u8);
            c.towers.push(ChallengeTower { tower: id.to_owned(), max, blocked });
        }
        // (Every tower at 0: none may be placed; an empty list would mean every tower.)
        if c.towers.is_empty() && !list.is_empty() {
            c.towers.push(ChallengeTower { tower: "None".into(), max: 0, blocked: [0; 3] });
        }
        c.towers.truncate(128);
    }
    if !c.valid() {
        return Err("This challenge's rules are outside what the Challenge Editor allows.".into());
    }
    // Its mods (challenge_mods): all of them, or it doesn't start (ChallengeNeedsContentX).
    if let Some(e) = body["_refs_error"].as_str() {
        return Err(format!("This challenge's mods couldn't be checked ({e})."));
    }
    if let Some(e) = body["_mods_error"].as_str() {
        return Err(format!("This challenge plays with content that did not download: {e}"));
    }
    let mods: Vec<String> = body["_mod_ids"].as_array().map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    Ok(Planned { map: crate::frontend::map_key(map), mode: mode_name, challenge: c, mods })
}

/// "Any hero" in a challenge's list is the player's picked hero: its entry takes that hero's id
/// (unless the hero is listed on its own, which then stands).
pub fn resolve_hero(c: &mut rrbtd6_coop::Challenge, hero: &str) {
    let own = c.towers.iter().any(|t| t.tower == hero);
    if own || hero.is_empty() {
        c.towers.retain(|t| t.tower != CHOSEN_HERO);
    } else if let Some(t) = c.towers.iter_mut().find(|t| t.tower == CHOSEN_HERO) {
        t.tower = hero.to_owned();
    }
}

/// The details' header line: "Medium Deflation on Tutorial • 835,019 plays • 147,161 upvotes • 92% wins".
#[cfg(test)]
pub fn details_line(body: &serde_json::Value) -> String {
    details_line_with(body, &|_, fallback| fallback.to_owned())
}
/// The same with the game's own names: `name(key, fallback)` looks a localization key up
/// ("Mode Clicks" is CHIMPS, "Tutorial" is Monkey Meadow).
pub fn details_line_with(body: &serde_json::Value, name: &dyn Fn(&str, &str) -> String) -> String {
    use crate::community_mods::count;
    let (d, m, map) = (body["difficulty"].as_str().unwrap_or(""), body["mode"].as_str().unwrap_or(""), body["map"].as_str().unwrap_or(""));
    let mut parts = vec![format!("{} {} \u{2022} {}", name(d, d), name(&format!("Mode {m}"), m), name(map, map))];
    let n = |k: &str| int(&body[k]).unwrap_or(0).max(0) as u64;
    parts.push(format!("{} plays", count(n("plays"))));
    parts.push(format!("{} upvotes", count(n("upvotes"))));
    if n("playsUnique") > 0 {
        parts.push(format!("{}% of players won", (n("winsUnique") * 100 / n("playsUnique")).min(100)));
    }
    parts.join(" \u{2022} ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rrbtd6_coop::codes::Fetched;

    const META: &str = r#"{"chunk_size":2,"index":"challenges","sorts":{"newest":{"chunks":2,"count":3},"plays":{"chunks":1,"count":2}},"total":10,"updated":"2026-12-08T15:45:12Z"}"#;

    fn chunk(sort: &str, n: usize, ids: &[&str]) -> String {
        let items: Vec<String> = ids.iter().map(|id| format!(r#"{{"id":"{id}","name":"Chal {id}","map":"Tutorial","created":"2026-01-01T00:00:00Z","plays":5,"upvotes":2}}"#)).collect();
        format!(r#"{{"index":"challenges","sort":"{sort}","n":{n},"items":[{}]}}"#, items.join(","))
    }

    #[test]
    fn reopening_reuses_the_first_chunk_and_refresh_discards_late_requests() {
        let mut loader = Loader::new(Kind::Challenges);
        loader.refresh();
        loader.tx.send(Answer::Meta(parse_meta(Kind::Challenges, META.as_bytes()))).unwrap();
        assert!(loader.poll());
        let rows = parse_chunk(Kind::Challenges, "newest", 0, 2, chunk("newest", 0, &["AAAAAAA"]).as_bytes());
        loader.tx.send(Answer::Chunk("newest".into(), 0, rows)).unwrap();
        assert!(loader.poll());
        let reopened = Loader::new(Kind::Challenges);
        assert_eq!(reopened.pager.rows("newest")[0].id, "AAAAAAA");
        let old = loader.tx.clone();
        loader.refresh();
        assert!(old.send(Answer::Meta(Err("old request".into()))).is_err());
        assert!(Loader::new(Kind::Challenges).pager.meta.is_none());
    }

    #[test]
    fn meta_and_chunks_parse_and_check() {
        let m = parse_meta(Kind::Challenges, META.as_bytes()).unwrap();
        assert_eq!(m.chunk_size, 2);
        assert_eq!(m.sorts["newest"], SortMeta { count: 3, chunks: 2 });
        assert!(parse_meta(Kind::Mods, META.as_bytes()).is_err(), "another index");
        assert!(parse_meta(Kind::Challenges, br#"{"index":"challenges","chunk_size":2,"sorts":{"x":{"count":9,"chunks":1}}}"#).is_err(), "count over chunks");
        assert!(parse_meta(Kind::Challenges, b"<html>").is_err());
        let items = parse_chunk(Kind::Challenges, "newest", 0, 2, chunk("newest", 0, &["AAAAAAA", "BBBBBBB"]).as_bytes()).unwrap();
        assert_eq!(items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["AAAAAAA", "BBBBBBB"]);
        assert_eq!(items[0].map, "Tutorial");
        assert!(parse_chunk(Kind::Challenges, "newest", 1, 2, chunk("newest", 0, &["AAAAAAA"]).as_bytes()).is_err(), "wrong n");
        assert!(parse_chunk(Kind::Challenges, "plays", 0, 2, chunk("newest", 0, &["AAAAAAA"]).as_bytes()).is_err(), "wrong sort");
        // Bad ids and names are left out; a chunk holds at most chunk_size.
        let bad = r#"{"index":"challenges","sort":"newest","n":0,"items":[{"id":"bad id!","name":"x"},{"id":"CCCCCCC","name":"  "},{"id":"DDDDDDD","name":"Bell\u0007"},{"id":"EEEEEEE","name":"ok"},{"id":"FFFFFFF","name":"ok"},{"id":"GGGGGGG","name":"ok"}]}"#;
        assert_eq!(parse_chunk(Kind::Challenges, "newest", 0, 2, bad.as_bytes()).unwrap().len(), 2);
        // Mods: 7 letters only.
        let mods = r#"{"index":"mods","sort":"plays","n":0,"items":[{"id":"ABCDEFG","name":"A"},{"id":"ABC1EFG","name":"B"}]}"#;
        assert_eq!(parse_chunk(Kind::Mods, "plays", 0, 96, mods.as_bytes()).unwrap().len(), 1);
    }

    #[test]
    fn pages_load_chunk_by_chunk() {
        let mut p = Pager::default();
        assert!(p.pending("newest", 8));
        assert_eq!(p.next_chunk("newest", 8), None, "nothing before meta.json");
        p.meta = Some(parse_meta(Kind::Challenges, META.as_bytes()));
        assert_eq!(p.count("newest"), 3);
        // Only the chunks the rows asked for: 1 row needs chunk 0, 3 rows chunk 1 too.
        assert_eq!(p.next_chunk("newest", 1), Some(0));
        p.insert("newest", 0, parse_chunk(Kind::Challenges, "newest", 0, 2, chunk("newest", 0, &["AAAAAAA", "BBBBBBB"]).as_bytes()));
        assert_eq!(p.next_chunk("newest", 2), None);
        assert_eq!(p.next_chunk("newest", 100), Some(1));
        assert_eq!(p.rows("newest").len(), 2);
        assert!(p.pending("newest", 3));
        // A failed chunk isn't asked for again until retry; its error shows.
        p.insert("newest", 1, Err("offline".into()));
        assert_eq!(p.next_chunk("newest", 3), None);
        assert_eq!(p.error("newest").as_deref(), Some("offline"));
        assert!(!p.pending("newest", 3));
        p.insert("newest", 1, Ok(vec![Item { id: "CCCCCCC".into(), name: "C".into(), author: String::new(), creator: String::new(), map: String::new(), created: String::new(), plays: 0, upvotes: 0 }]));
        assert_eq!(p.rows("newest").iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["AAAAAAA", "BBBBBBB", "CCCCCCC"]);
        assert_eq!(p.next_chunk("newest", 100), None, "all loaded");
        assert!(p.error("newest").is_none());
        // Rows stop at the first missing chunk; lookups see every sort.
        assert!(p.rows("plays").is_empty());
        assert_eq!(p.find("CCCCCCC").map(|i| i.name.as_str()), Some("C"));
        assert_eq!(indexed_line(&p, Kind::Challenges, "newest"), "Indexed 3 of 10 BTD6 community challenges (updated 2026-12-08)");
    }

    fn body() -> serde_json::Value {
        serde_json::json!({"name":"1 monkey vs 1 ZOMG","id":"ZMHGUWC","map":"Tutorial","mode":"Deflation","difficulty":"Easy",
            "disableMK":false,"disablePowers":true,"disableSelling":true,"startingCash":80001,"abilityCooldownReductionMultiplier":1,
            "leastCashUsed":-1,"leastTiersUsed":-1,"noContinues":false,"removeableCostMultiplier":-1,"roundSets":["default"],
            "lives":0,"maxLives":0,"startRound":80,"endRound":80,"maxTowers":1,"maxParagons":0,"plays":835053,"upvotes":147165,"playsUnique":100,"winsUnique":90,
            "_bloonModifiers":{"speedMultiplier":1.5,"moabSpeedMultiplier":1,"regrowRateMultiplier":1,"healthMultipliers":{"bloons":1,"moabs":2.25},"allCamo":true,"allRegen":false},
            "_towers":[{"tower":"ChosenPrimaryHero","max":0},{"tower":"Quincy","max":1,"path1NumBlockedTiers":0,"path2NumBlockedTiers":0,"path3NumBlockedTiers":0},
                {"tower":"Gwendolin","max":0},{"tower":"DartMonkey","max":-1,"path1NumBlockedTiers":2,"path2NumBlockedTiers":0,"path3NumBlockedTiers":5},{"tower":"BombShooter","max":0}]})
    }

    #[test]
    fn a_challenges_rules_map_to_the_editors() {
        let maps = vec!["Tutorial".to_owned(), "Logs".to_owned()];
        let p = plan(&body(), &maps).unwrap();
        assert_eq!(p.map, "tutorial");
        assert_eq!(p.mode, "Easy Deflation");
        let c = &p.challenge;
        assert_eq!((c.cash, c.lives, c.max_lives, c.start_round, c.end_round), (80001, -1, -1, 80, 80));
        assert_eq!((c.max_towers, c.max_paragons), (1, 0));
        assert_eq!((c.bloon_speed, c.moab_speed, c.moab_health, c.bloon_health, c.regrow_rate, c.ability_cooldown, c.removable_cost), (150, 100, 225, 100, 100, 100, 100));
        assert!(c.all_camo && !c.all_regen && c.disable_powers && c.disable_selling && !c.disable_mk);
        assert_eq!(c.special, 0);
        assert!(c.round_sets.is_empty(), "default is the mode's own");
        assert_eq!(c.towers.iter().map(|t| (t.tower.as_str(), t.max, t.blocked)).collect::<Vec<_>>(), [("Quincy", 1, [0, 0, 0]), ("DartMonkey", -1, [2, 0, 5])]);
        assert!(c.valid());
        // Least cash / tiers, another round set, a disabled removal cost.
        let mut b = body();
        b["leastCashUsed"] = 2000.into();
        b["roundSets"] = serde_json::json!(["default", "AlternateRoundSet"]);
        b["removeableCostMultiplier"] = 999999.0.into();
        b["lives"] = 5.into();
        let c = plan(&b, &maps).unwrap().challenge;
        assert_eq!((c.special, c.special_amount, c.lives), (1, 2000, 5));
        assert_eq!(c.round_sets, ["AlternateRoundSet"]);
        assert_eq!(c.removable_cost, rrbtd6_coop::REMOVABLE_DISABLED);
        // A map or mode RustTD6 lacks is refused with the reason.
        b["map"] = "Nowhere".into();
        assert!(plan(&b, &maps).unwrap_err().contains("Nowhere"));
        // A custom map challenge: the referenced map's key, or why not.
        let mut b = body();
        b["map"] = "BaseEditorMap".into();
        assert!(plan(&b, &maps).unwrap_err().contains("custom map"));
        b["_custom_map"] = "ZFVOHRM".into();
        assert_eq!(plan(&b, &maps).unwrap().map, "custommap-zfvohrm");
        // Its mods: the imported ids in reference order, or it doesn't start.
        let mut b = body();
        assert!(plan(&b, &maps).unwrap().mods.is_empty());
        b["_mod_ids"] = serde_json::json!(["btd6-b", "btd6-a"]);
        assert_eq!(plan(&b, &maps).unwrap().mods, ["btd6-b", "btd6-a"]);
        b["_mods_error"] = "ZFVOFXK (not imported)".into();
        assert!(plan(&b, &maps).unwrap_err().contains("did not download: ZFVOFXK"));
        let mut b = body();
        b["mode"] = "Sandbox".into();
        assert!(plan(&b, &maps).is_err());
        // Every tower at 0: nothing may be placed (not "every tower").
        let mut b = body();
        b["_towers"] = serde_json::json!([{"tower":"DartMonkey","max":0}]);
        assert_eq!(plan(&b, &maps).unwrap().challenge.towers.len(), 1);
        assert_eq!(plan(&b, &maps).unwrap().challenge.towers[0].max, 0);
        // (A difficulty and mode game.json has no model for: refused, not approximated.)
        let mut b = body();
        b["difficulty"] = "Medium".into();
        assert!(plan(&b, &maps).unwrap_err().contains("Medium Deflation"));
        assert_eq!(details_line(&body()), "Easy Deflation \u{2022} Tutorial \u{2022} 835,053 plays \u{2022} 147,165 upvotes \u{2022} 90% of players won");
    }

    #[test]
    fn modes_and_the_chosen_hero() {
        assert_eq!(mode_name("Medium", "Standard").as_deref(), Some("Medium"));
        assert_eq!(mode_name("Easy", "Deflation").as_deref(), Some("Easy Deflation"));
        assert_eq!(mode_name("Hard", "Clicks").as_deref(), Some("CHIMPS"));
        assert_eq!(mode_name("Hard", "Impoppable").as_deref(), Some("Impoppable"));
        assert_eq!(mode_name("Hard", "DoubleMoabHealth").as_deref(), Some("Hard DoubleMoabHealth"));
        assert_eq!(mode_name("Hard", "Sandbox"), None);
        assert_eq!(mode_name("Medium", "Deflation"), None);
        assert_eq!(mode_name("Expert", "Standard"), None);
        let tower = |id: &str, max| rrbtd6_coop::ChallengeTower { tower: id.into(), max, blocked: [0; 3] };
        let mut c = rrbtd6_coop::Challenge { towers: vec![tower(CHOSEN_HERO, 1), tower("DartMonkey", -1)], ..Default::default() };
        resolve_hero(&mut c, "Adora");
        assert_eq!(c.towers[0].tower, "Adora");
        let mut c = rrbtd6_coop::Challenge { towers: vec![tower(CHOSEN_HERO, 1), tower("Adora", 2)], ..Default::default() };
        resolve_hero(&mut c, "Adora");
        assert_eq!(c.towers.iter().map(|t| (t.tower.as_str(), t.max)).collect::<Vec<_>>(), [("Adora", 2)]);
    }

    #[test]
    fn challenges_are_fetched_once_and_kept() {
        let dir = std::env::temp_dir().join(format!("rrbtd6-chal-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let answer = serde_json::json!({"success":true,"error":null,"body":body()}).to_string();
        let calls = std::cell::Cell::new(0);
        let ok = |_: &str| { calls.set(calls.get() + 1); Ok(Fetched { status: 200, etag: None, body: answer.clone().into_bytes() }) };
        let b = fetch_challenge_with(&dir, "ZMHGUWC", 1000, ok).unwrap();
        assert_eq!(b["map"], "Tutorial");
        // Kept: no second request within REFETCH_SECS; offline later still answers from the copy.
        fetch_challenge_with(&dir, "ZMHGUWC", 1000 + 60, ok).unwrap();
        assert_eq!(calls.get(), 1);
        let down = |_: &str| -> Result<Fetched, String> { Err("no network".into()) };
        assert_eq!(fetch_challenge_with(&dir, "ZMHGUWC", 1000 + REFETCH_SECS + 1, down).unwrap()["id"], "ZMHGUWC");
        assert_eq!(cached_codes(&dir), ["ZMHGUWC"]);
        // Unknown codes and errors are worded; nothing kept.
        let missing = |_: &str| Ok(Fetched { status: 404, etag: None, body: Vec::new() });
        assert!(fetch_challenge_with(&dir, "QQQQQQQ", 1000, missing).unwrap_err().contains("No BTD6 challenge"));
        let refused = |_: &str| Ok(Fetched { status: 200, etag: None, body: br#"{"success":false,"error":"Invalid challenge ID","body":null}"#.to_vec() });
        assert!(fetch_challenge_with(&dir, "QQQQQQQ", 1000, refused).unwrap_err().contains("Invalid challenge ID"));
        assert!(fetch_challenge_with(&dir, "QQQQQQQ", 1000, down).unwrap_err().contains("internet"));
        assert!(fetch_challenge_with(&dir, "../etc", 1000, ok).is_err());
        assert_eq!(cached_codes(&dir), ["ZMHGUWC"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn challenge_codes_parse_like_the_game() {
        use crate::community_mods::parse_code_of;
        assert_eq!(parse_code_of(" ZMHGUWC ", "Challenge").unwrap(), "ZMHGUWC");
        assert_eq!(parse_code_of("https://join.btd6.com/Challenge/ZMHGUWC", "Challenge").unwrap(), "ZMHGUWC");
        assert!(parse_code_of("https://join.btd6.com/Mod/ABCDEFG", "Challenge").unwrap_err().contains("mod"));
        assert!(parse_code_of("abc", "Challenge").unwrap_err().contains("challenge code"));
    }
}

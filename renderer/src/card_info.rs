//! What a Content Browser challenge card shows beyond the minimal community index (code, name,
//! map, plays, upvotes): the creator's name, avatar and banner, and the win rate, from Ninja
//! Kiwi's public Open Data API (`data.ninjakiwi.com/btd6/challenges/challenge/<code>` and
//! `.../btd6/users/<id>`), fetched only for the cards on screen: a bounded set of requests with a shared
//! rate-limit cooldown. Successful responses stay on disk.
use crate::community_index::{cached, challenge_folder, fetch_challenge_with};
use crate::community_mods::now;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const NK_USER: &str = "https://data.ninjakiwi.com/btd6/users/";
const NK_MAP: &str = "https://data.ninjakiwi.com/btd6/maps/map/";
const MAX_ANSWER: u64 = 1024 * 1024;
const MAX_IMAGE: u64 = 2 * 1024 * 1024;
/// (Banners are 2560 x 320.)
const IMAGE_SIDE: u32 = 4096;
const TIMEOUT: Duration = Duration::from_secs(8);
/// A failed request waits this long before it is asked again.
const RETRY: Duration = Duration::from_secs(45);
const TRIES: u32 = 3;
const GAP: Duration = Duration::from_millis(225);
const MAX_IN_FLIGHT: usize = 4;
const IDLE_SCAN_GAP: Duration = Duration::from_millis(150);
const RATE_LIMIT_COOLDOWN: Duration = Duration::from_secs(60);

/// What a card shows of its challenge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub creator: Option<String>,
    pub avatar: Option<PathBuf>,
    pub banner: Option<PathBuf>,
    /// The game's own sprites for the same pictures, shown when the download isn't in (or NK has none):
    /// ProfileAvatarNN / ProfileBannerNN, else the default banner (what the game shows for a missing banner).
    pub avatar_sprite: Option<String>,
    pub banner_sprite: Option<String>,
    /// A map's preview picture (Maps tab cards).
    pub map_image: Option<PathBuf>,
    pub plays: u64,
    pub wins: u64,
    pub upvotes: u64,
    pub upvotes_known: bool,
}
impl Info {
    /// ChallengePanel's win percentage text.
    pub fn win_percent(&self) -> String {
        let p = if self.plays == 0 { 0 } else { (self.wins * 100 / self.plays).min(100) };
        format!("{p}%")
    }
}

fn user_id(creator_url: &str) -> Option<String> {
    let id = creator_url.strip_prefix(NK_USER)?;
    (id.len() >= 8 && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_owned())
}
fn image_name(url: &str) -> Option<String> {
    let name = url.strip_prefix("https://static-api.nkstatic.com/")?.rsplit('/').next()?;
    (name.ends_with(".png") && name.len() <= 120 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')).then(|| name.to_owned())
}
fn user_file(dir: &Path, id: &str) -> PathBuf { dir.join("users").join(format!("{id}.json")) }
fn image_file(dir: &Path, name: &str) -> PathBuf { dir.join("images").join(name) }
/// The sprite name an image file is registered under.
pub fn sprite_name(path: &Path) -> String {
    format!("nk-img/{}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

fn read_user(dir: &Path, id: &str) -> Option<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(user_file(dir, id)).ok()?).ok()?;
    v["body"].is_object().then(|| v["body"].clone())
}

/// The next thing a card needs: a challenge answer, then its creator's, then the two pictures.
enum Need { Challenge(String), User(String), Image(String), MapBody(String), MapPreview(String) }
/// Maps' answers are kept apart from challenges' (the same code could name both).
fn kept_dir(dir: &Path, maps: bool) -> PathBuf { if maps { dir.join("maps") } else { dir.to_owned() } }
fn custom_map_code(body: &serde_json::Value) -> Option<&str> {
    body["_custom_map"].as_str().filter(|c| crate::community_index::Kind::Maps.valid_id(c))
}
fn preview_file(dir: &Path, code: &str) -> PathBuf { image_file(dir, &format!("map-{code}.png")) }
/// Everything still missing for a card, in the order it is asked (a failed one is skipped by the
/// driver, not allowed to hold up the rest).
fn needs(dir: &Path, code: &str, maps: bool, creator: &str) -> Vec<Need> {
    let Some((body, _)) = cached(&kept_dir(dir, maps), code) else {
        if !maps { return vec![Need::Challenge(code.to_owned())]; }
        let mut out = Vec::new();
        if !preview_file(dir, code).exists() { out.push(Need::MapPreview(code.to_owned())); }
        out.push(Need::MapBody(code.to_owned()));
        creator_needs(dir, creator, &mut out);
        return out;
    };
    let mut out = Vec::new();
    if !maps && body["map"].as_str() == Some(crate::custom_maps::EDITOR_MAP) && !body["_custom_map"].is_string() && !body["_custom_map_error"].is_string() {
        out.push(Need::Challenge(code.to_owned()));
    }
    if maps && !preview_file(dir, code).exists() { out.push(Need::MapPreview(code.to_owned())); }
    // (A challenge on a custom map shows that map's preview: its code is in the answer once the
    // document was read, community_index::fetch_challenge_with.)
    if let Some(map) = custom_map_code(&body) {
        if !preview_file(dir, map).exists() { out.push(Need::MapPreview(map.to_owned())); }
    }
    creator_needs(dir, body["creator"].as_str().filter(|s| !s.is_empty()).unwrap_or(creator), &mut out);
    out
}

fn creator_needs(dir: &Path, creator: &str, out: &mut Vec<Need>) {
    if let Some(id) = user_id(creator) {
        match read_user(dir, &id) {
            None => out.push(Need::User(id)),
            Some(user) => for key in ["avatarURL", "bannerURL"] {
                if let Some(url) = user[key].as_str() {
                    if let Some(name) = image_name(url) {
                        if !image_file(dir, &name).exists() { out.push(Need::Image(url.to_owned())); }
                    }
                }
            },
        }
    }
}
/// The first of them (tests).
#[cfg(test)]
fn next_need(dir: &Path, code: &str, maps: bool) -> Option<Need> { needs(dir, code, maps, "").into_iter().next() }

/// What the cards can show now, from what is kept.
pub fn info(root: &Path, code: &str, maps: bool) -> Info {
    info_with_creator(root, code, maps, "")
}

pub fn info_with_creator(root: &Path, code: &str, maps: bool, creator: &str) -> Info {
    let dir = challenge_folder(root);
    let body = cached(&kept_dir(&dir, maps), code).map(|(body, _)| body).unwrap_or_default();
    let n = |k: &str| body[k].as_u64().unwrap_or(0);
    let mut out = Info { plays: n("plays"), wins: n("wins"), upvotes: n("upvotes"), upvotes_known: body["upvotes"].is_u64(), ..Info::default() };
    if maps { out.map_image = Some(preview_file(&dir, code)).filter(|p| p.exists()); }
    else if let Some(map) = custom_map_code(&body) { out.map_image = Some(preview_file(&dir, map)).filter(|p| p.exists()); }
    if let Some(user) = user_id(body["creator"].as_str().filter(|s| !s.is_empty()).unwrap_or(creator)).and_then(|id| read_user(&dir, &id)) {
        out.creator = user["displayName"].as_str().map(|s| s.chars().take(40).collect());
        let file = |k: &str| user[k].as_str().and_then(image_name).map(|n| image_file(&dir, &n)).filter(|p| p.exists());
        let stem = |k: &str| user[k].as_str().and_then(image_name).and_then(|n| n.split_once('_').map(|(_, r)| r.trim_end_matches(".png").to_owned()));
        out.avatar_sprite = stem("avatarURL").filter(|n| n.strip_prefix("ProfileAvatar").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())));
        out.banner_sprite = Some(stem("bannerURL").filter(|n| n.strip_prefix("ProfileBanner").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))).unwrap_or_else(|| "BannerDefault".to_owned()));
        out.avatar = file("avatarURL");
        out.banner = file("bannerURL");
    }
    out
}

pub struct Cards {
    tx: mpsc::Sender<(String, Result<(), String>)>,
    rx: mpsc::Receiver<(String, Result<(), String>)>,
    flying: std::collections::HashSet<String>,
    last: Option<Instant>,
    last_scan: Option<Instant>,
    rate_limited_at: Option<Instant>,
    /// What failed and when: asked again after RETRY (a transient answer shouldn't blank a card for the session).
    failed: std::collections::HashMap<String, Instant>,
    /// How many times each failed: after TRIES it is not asked again this run (NK has no answer for it).
    tries: std::collections::HashMap<String, u32>,
}
impl Default for Cards {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, flying: Default::default(), last: None, last_scan: None, rate_limited_at: None, failed: std::collections::HashMap::new(), tries: std::collections::HashMap::new() }
    }
}
impl Cards {
    pub fn preview_unavailable(&self, code: &str) -> bool {
        self.failed.contains_key(&format!("p:{code}"))
    }

    /// Drives the fetching for the codes on screen. `blocked`: another Open Data request is in
    /// flight (the one for an opened challenge): wait. True when an answer landed (repaint).
    pub fn drive(&mut self, root: &Path, items: &[crate::community_index::Item], blocked: bool, maps: bool) -> bool {
        let mut landed = false;
        while let Ok((key, result)) = self.rx.try_recv() {
            self.flying.remove(&key);
            landed = true;
            if let Err(error) = result {
                if error == "429" {
                    self.rate_limited_at = Some(Instant::now());
                }
                *self.tries.entry(key.clone()).or_default() += 1;
                self.failed.insert(key, Instant::now());
            }
        }
        if cfg!(test) || blocked || self.flying.len() >= MAX_IN_FLIGHT
            || self.rate_limited_at.is_some_and(|t| t.elapsed() < RATE_LIMIT_COOLDOWN)
            || self.last.is_some_and(|t| t.elapsed() < GAP)
        {
            return landed;
        }
        if !landed && self.last_scan.is_some_and(|t| t.elapsed() < IDLE_SCAN_GAP) {
            return false;
        }
        self.last_scan = Some(Instant::now());
        let dir = challenge_folder(root);
        // Map previews need only the code. Keep them independent of metadata failures.
        let needs: Vec<Need> = items.iter().flat_map(|item| needs(&dir, &item.id, maps, &item.creator)).collect();
        let rank = |n: &Need| match n { Need::Challenge(_) | Need::MapPreview(_) => 0, Need::User(_) => 1, Need::MapBody(_) => 2, Need::Image(_) => 3 };
        let mut pick: Option<(String, Need)> = None;
        for need in needs {
            let key = match &need { Need::Challenge(c) => format!("c:{c}"), Need::User(u) => format!("u:{u}"), Need::Image(i) => format!("i:{i}"), Need::MapBody(c) => format!("m:{c}"), Need::MapPreview(c) => format!("p:{c}") };
            if self.flying.contains(&key) || self.failed.get(&key).is_some_and(|t| t.elapsed() < RETRY) || self.tries.get(&key).is_some_and(|n| *n >= TRIES) { continue; }
            if pick.as_ref().is_none_or(|(_, p)| rank(&need) < rank(p)) { pick = Some((key, need)); }
        }
        if let Some((key, need)) = pick {
            self.flying.insert(key.clone());
            self.last = Some(Instant::now());
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let started = Instant::now();
                let r = run(&dir, need);
                // (RRBTD6_CARDLOG=1: one line per request in card_log.txt, to see what is slow.)
                if std::env::var_os("RRBTD6_CARDLOG").is_some() {
                    use std::io::Write;
                    eprintln!("card {key} {:?} {} ms (log: {})", r, started.elapsed().as_millis(), dir.join("card_log.txt").display());
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("card_log.txt")) {
                        let _ = writeln!(f, "{key} {} {} ms", match &r { Ok(()) => "ok".to_owned(), Err(e) => format!("err({e})") }, started.elapsed().as_millis());
                    }
                }
                let _ = tx.send((key, r));
            });
        }
        landed
    }
}

fn fetch_image(url: &str) -> Result<Vec<u8>, String> {
    let response = rrbtd6_coop::codes::https_fetch(url, MAX_IMAGE, None, TIMEOUT)?;
    if !(200..300).contains(&response.status) { return Err(response.status.to_string()); }
    Ok(response.body)
}

fn run(dir: &Path, need: Need) -> Result<(), String> {
    match need {
        Need::Challenge(code) => {
            let mut rate_limited = false;
            let body = fetch_challenge_with(dir, &code, now(), |url| {
                let response = rrbtd6_coop::codes::https_fetch(url, MAX_ANSWER, None, TIMEOUT)?;
                rate_limited = response.status == 429;
                Ok(response)
            });
            if rate_limited { return Err("429".into()); }
            let mut body = body?;
            // A challenge on a community custom map: note which map (its preview is the card's picture).
            if body["map"].as_str() == Some(crate::custom_maps::EDITOR_MAP) && !body["_custom_map"].is_string() {
                std::thread::sleep(GAP);
                let maps = dir.parent().unwrap_or(dir).join(crate::custom_maps::FOLDER);
                match crate::custom_maps::resolve_challenge(&mut body, &maps, &code) {
                    Ok(()) => { let keep = serde_json::json!({"fetched": now(), "body": body}); let _ = crate::save_file::write(&dir.join(format!("{code}.json")), keep.to_string().as_bytes()); }
                    Err(e) => {
                        // (Kept, so a map that can't be had isn't asked for again by every card.)
                        body["_custom_map_error"] = e.clone().into();
                        let keep = serde_json::json!({"fetched": now(), "body": body});
                        let _ = crate::save_file::write(&dir.join(format!("{code}.json")), keep.to_string().as_bytes());
                        return Err(e);
                    }
                }
            }
            Ok(())
        }
        Need::MapBody(code) => {
            let r = rrbtd6_coop::codes::https_fetch(&format!("{NK_MAP}{code}"), MAX_ANSWER, None, TIMEOUT)?;
            if !(200..300).contains(&r.status) { return Err(r.status.to_string()); }
            let v: serde_json::Value = serde_json::from_slice(&r.body).map_err(|e| e.to_string())?;
            if v["success"].as_bool() != Some(true) || !v["body"].is_object() { return Err("no such map".into()); }
            let b = &v["body"];
            let keep = serde_json::json!({"fetched": now(), "body": {"name": b["name"], "creator": b["creator"], "plays": b["plays"], "wins": b["wins"], "losses": b["losses"], "upvotes": b["upvotes"]}});
            let md = kept_dir(dir, true);
            std::fs::create_dir_all(&md).map_err(|e| e.to_string())?;
            crate::save_file::write(&md.join(format!("{code}.json")), keep.to_string().as_bytes()).map_err(|e| e.to_string())
        }
        Need::MapPreview(code) => {
            // (NK serves the preview as a JPEG; kept as a PNG, the sprites' format.)
            let bytes = fetch_image(&format!("{NK_MAP}{code}/preview"))?;
            let img = image::load_from_memory(&bytes).map_err(|_| "not a picture".to_owned())?;
            if img.width() > IMAGE_SIDE || img.height() > IMAGE_SIDE { return Err("image too large".into()); }
            std::fs::create_dir_all(dir.join("images")).map_err(|e| e.to_string())?;
            img.to_rgba8().save_with_format(preview_file(dir, &code), image::ImageFormat::Png).map_err(|e| e.to_string())
        }
        Need::User(id) => {
            let r = rrbtd6_coop::codes::https_fetch(&format!("{NK_USER}{id}"), MAX_ANSWER, None, TIMEOUT)?;
            if !(200..300).contains(&r.status) { return Err(r.status.to_string()); }
            let v: serde_json::Value = serde_json::from_slice(&r.body).map_err(|e| e.to_string())?;
            if v["success"].as_bool() != Some(true) { return Err("no such player".into()); }
            // (Only what a card shows is kept.)
            let b = &v["body"];
            let keep = serde_json::json!({"fetched": now(), "body": {"displayName": b["displayName"], "avatarURL": b["avatarURL"], "bannerURL": b["bannerURL"]}});
            std::fs::create_dir_all(dir.join("users")).map_err(|e| e.to_string())?;
            crate::save_file::write(&user_file(dir, &id), keep.to_string().as_bytes()).map_err(|e| e.to_string())
        }
        Need::Image(url) => {
            let name = image_name(&url).ok_or("odd image address")?;
            let bytes = fetch_image(&url)?;
            let (w, h) = crate::modding::png_size(&bytes).ok_or("not a PNG")?;
            if w > IMAGE_SIDE || h > IMAGE_SIDE { return Err("image too large".into()); }
            std::fs::create_dir_all(dir.join("images")).map_err(|e| e.to_string())?;
            crate::save_file::write(&image_file(dir, &name), &bytes).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn needs_come_in_order_and_info_reads_what_is_kept() {
        let root = std::env::temp_dir().join(format!("rusttd6-cardinfo-{}", std::process::id())).join("extract");
        let dir = challenge_folder(&root);
        assert!(dir.starts_with(root.parent().unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("users")).unwrap();
        assert!(matches!(needs(&dir, "ABCDEFG", true, "").as_slice(), [Need::MapPreview(_), Need::MapBody(_)]));
        let preview = preview_file(&dir, "ABCDEFG");
        std::fs::create_dir_all(preview.parent().unwrap()).unwrap();
        std::fs::write(&preview, b"cached").unwrap();
        assert_eq!(info(&root, "ABCDEFG", true).map_image, Some(preview));
        assert!(matches!(next_need(&dir, "ABCDEFG", true), Some(Need::MapBody(_))));
        assert!(matches!(next_need(&dir, "ABCDEFG", false), Some(Need::Challenge(_))));
        let id = "9fee1789d697f0ac4c178b1e0d73b774cb041eef9842dc3c";
        let profile = format!("{NK_USER}{id}");
        assert!(needs(&dir, "ABCDEFG", true, &profile).iter().any(|n| matches!(n, Need::User(u) if u == id)));
        let body = serde_json::json!({"map": "Cubism", "creator": format!("{NK_USER}{id}"), "plays": 8, "wins": 3});
        std::fs::write(dir.join("ABCDEFG.json"), serde_json::json!({"fetched": 1, "body": body}).to_string()).unwrap();
        assert!(matches!(next_need(&dir, "ABCDEFG", false), Some(Need::User(u)) if u == id));
        let av = "https://static-api.nkstatic.com/appdocs/4/assets/opendata/db32_ProfileAvatar01.png";
        std::fs::write(user_file(&dir, id), serde_json::json!({"fetched": 1, "body": {"displayName": "UberPotato", "avatarURL": av}}).to_string()).unwrap();
        assert_eq!(info_with_creator(&root, "ABCDEFG", true, &profile).creator.as_deref(), Some("UberPotato"));
        assert!(matches!(next_need(&dir, "ABCDEFG", false), Some(Need::Image(u)) if u == av));
        std::fs::create_dir_all(dir.join("images")).unwrap();
        std::fs::write(image_file(&dir, "db32_ProfileAvatar01.png"), b"x").unwrap();
        assert!(next_need(&dir, "ABCDEFG", false).is_none());
        assert!(image_name("https://evil.example/a.png").is_none() && user_id("https://data.ninjakiwi.com/btd6/users/../x").is_none());
        assert_eq!(Info { plays: 8, wins: 3, ..Info::default() }.win_percent(), "37%");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live check (network): a map's answer, creator, picture and preview land in the folder.
    #[test]
    #[ignore]
    fn live_map_card_fetch() {
        let dir = std::env::temp_dir().join(format!("rusttd6-livemap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = Instant::now();
        for code in ["ZFVOUGE", "ZMYWROV"] {
            while let Some(need) = next_need(&dir, code, true) {
                let label = match &need { Need::MapBody(_) => "body", Need::User(_) => "user", Need::Image(_) => "image", Need::MapPreview(_) => "preview", _ => "other" };
                let r = run(&dir, need);
                eprintln!("{code} {label}: {:?} at {:?}", r, t.elapsed());
                if r.is_err() { break; }
            }
            eprintln!("{code}: {:?}", info(dir.parent().unwrap(), code, true));
        }
    }
}

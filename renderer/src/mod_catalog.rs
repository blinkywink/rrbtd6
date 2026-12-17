//! The online mod catalogue (https://github.com/blinkywink/rusttd6-mods): its index.json, each
//! mod's verified zip, and its icon and gallery images (downloaded on demand into a verified
//! cache). Everything runs off the main thread; a failure leaves the local mods untouched.
//!
//! index.json (index_version 1): `mods`, each {id, name, version, api_version, description,
//! author, folder, download, size, sha256, tags, icon?, gallery?}; `icon` and each `gallery` item
//! are {url, size, sha256}. Downloads are https only, from GitHub's hosts.
//!
//! Install / update: the zip must have the listed size and SHA-256, hold only files under
//! `<folder>/` (no absolute paths, no `..`, at most MAX_FILES files, and under MAX_UNPACKED = 10 MiB in all), and
//! its mod.json must be the listed id and version and pass Manifest::parse as a local mod does.
//! It is unpacked into a dot folder beside the mods (Catalog::scan skips those), then swapped in
//! for the installed copy in one rename; settings live in settings.json, keyed by the mod's id,
//! so they're kept.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub const INDEX_URL: &str = "https://raw.githubusercontent.com/blinkywink/rusttd6-mods/main/index.json";
pub(crate) const MAX_INDEX: u64 = 1024 * 1024;
use rrbtd6_coop::mods::{MAX_MOD_BYTES, MOD_TOO_BIG};
/// The zip file itself: a mod is under MAX_MOD_BYTES unpacked, manifest included, and a zip of
/// incompressible files is that plus its headers (at most MAX_FILES entries of well under 256 bytes each).
const MAX_ZIP: u64 = MAX_MOD_BYTES + 128 * 1024;
const MAX_ART: u64 = 4 * 1024 * 1024;
const MAX_FILES: usize = 512;
/// Unpacked, mod.json and every other file together: less than this (the same limit as a local mod).
const MAX_UNPACKED: u64 = MAX_MOD_BYTES;
/// Hosts a catalogue download may come from (release downloads redirect to GitHub's object store;
/// https_get only follows https).
const HOSTS: [&str; 3] = ["https://github.com/", "https://raw.githubusercontent.com/", "https://objects.githubusercontent.com/"];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Art {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct CatalogMod {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    pub folder: String,
    pub download: String,
    pub size: u64,
    pub sha256: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub icon: Option<Art>,
    #[serde(default)]
    pub gallery: Vec<Art>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Index {
    pub index_version: u32,
    pub mods: Vec<CatalogMod>,
}

fn hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn url_ok(u: &str) -> bool {
    HOSTS.iter().any(|h| u.starts_with(h)) && u.len() <= 512 && !u.contains("..") && u.bytes().all(|b| b > b' ' && b < 0x7f)
}
fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)) && id.as_bytes()[0].is_ascii_alphanumeric()
}
fn art_ok(a: &Art) -> bool {
    url_ok(&a.url) && hex64(&a.sha256) && a.size > 0 && a.size <= MAX_ART
}

/// index.json, checked: version 1, this client's mod API only, every field within bounds.
/// Entries that fail are left out (the rest still list); a bad file is an error.
pub fn parse_index(bytes: &[u8]) -> Result<Index, String> {
    if bytes.len() as u64 > MAX_INDEX {
        return Err("The catalogue is too big".into());
    }
    let mut index: Index = serde_json::from_slice(bytes).map_err(|e| format!("The catalogue isn't valid: {e}"))?;
    if index.index_version != 1 {
        return Err(format!("This client reads catalogue version 1, not {}", index.index_version));
    }
    index.mods.retain(|m| {
        id_ok(&m.id) && id_ok(&m.folder) && (1..=crate::modding::API_VERSION).contains(&m.api_version)
            && !m.name.trim().is_empty() && m.name.len() <= 80 && !m.version.is_empty() && m.version.len() <= 32
            && m.description.len() <= 1024 && m.author.len() <= 64 && m.tags.len() <= 16 && m.tags.iter().all(|t| t.len() <= 32)
            && url_ok(&m.download) && hex64(&m.sha256) && m.size > 0 && m.size <= MAX_ZIP
            && m.icon.as_ref().is_none_or(art_ok) && m.gallery.len() <= crate::modding::MAX_GALLERY && m.gallery.iter().all(art_ok)
            && [&m.name, &m.version, &m.description, &m.author].iter().all(|s| !s.chars().any(|c| c.is_control() && (s.as_str() != m.description.as_str() || !matches!(c, '\n' | '\r' | '\t'))))
    });
    let mut seen = std::collections::HashSet::new();
    index.mods.retain(|m| seen.insert(m.id.clone()));
    Ok(index)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Bytes downloaded for a listed size and hash: refused unless both match.
pub fn verify(bytes: &[u8], size: u64, sha256: &str) -> Result<(), String> {
    if bytes.len() as u64 != size {
        return Err(format!("The download is {} bytes, the catalogue says {size}", bytes.len()));
    }
    if sha256_hex(bytes) != sha256 {
        return Err("The download doesn't match the catalogue's checksum".into());
    }
    Ok(())
}

/// A zip entry name inside `<folder>/`: relative, no `..`, no backslashes or drive letters,
/// plain segments.
pub fn zip_path_ok(name: &str, folder: &str) -> bool {
    let Some(rest) = name.strip_prefix(&format!("{folder}/")) else { return false };
    !name.contains('\\') && !name.contains(':') && !name.starts_with('/')
        && rest.split('/').all(|seg| seg != ".." && seg != "." && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b)))
}

/// Unpacks a verified zip into `mods_dir/<id>` (replacing the installed copy of that id, wherever
/// its folder is). Returns the installed version.
pub fn install_bytes(mods_dir: &Path, entry: &CatalogMod, bytes: &[u8]) -> Result<String, String> {
    verify(bytes, entry.size, &entry.sha256)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "The mod's zip can't be read".to_owned())?;
    if zip.len() > MAX_FILES {
        return Err("The mod's zip has too many files".into());
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|_| "The mod's zip can't be read".to_owned())?;
        if !zip_path_ok(f.name(), &entry.folder) {
            return Err(format!("The mod's zip has a file outside its folder: {}", f.name()));
        }
        total = total.saturating_add(f.size());
        if total >= MAX_UNPACKED {
            return Err(MOD_TOO_BIG.into());
        }
    }
    std::fs::create_dir_all(mods_dir).map_err(|e| e.to_string())?;
    let stage = mods_dir.join(format!(".installing-{}-{}", entry.id, std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    let result = (|| -> Result<(), String> {
        let mut written = 0u64;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|_| "The mod's zip can't be read".to_owned())?;
            let rest = &f.name()[entry.folder.len() + 1..];
            let out = stage.join(rest);
            if f.is_dir() || rest.is_empty() {
                std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
                continue;
            }
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let mut buf = Vec::with_capacity(f.size().min(MAX_UNPACKED) as usize);
            std::io::copy(&mut (&mut f).take(MAX_UNPACKED), &mut buf).map_err(|_| "The mod's zip can't be unpacked".to_owned())?;
            // (The sizes the zip declares can lie; what is written counts.)
            written += buf.len() as u64;
            if written >= MAX_UNPACKED {
                return Err(MOD_TOO_BIG.into());
            }
            std::fs::write(&out, buf).map_err(|e| e.to_string())?;
        }
        let manifest = std::fs::read(stage.join("mod.json")).map_err(|_| "The mod has no mod.json".to_owned())?;
        let m = crate::modding::Manifest::parse(&manifest)?;
        if m.id != entry.id || m.version != entry.version {
            return Err(format!("The mod's mod.json is {} {}, the catalogue says {} {}", m.id, m.version, entry.id, entry.version));
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(e);
    }
    // The installed copy of this id (its folder may be named otherwise), swapped out in one rename.
    let installed = crate::modding::Catalog::scan(mods_dir).entries.into_iter()
        .find(|e| e.manifest.as_ref().is_ok_and(|m| m.id == entry.id)).map(|e| mods_dir.join(e.folder));
    let target = installed.clone().unwrap_or_else(|| mods_dir.join(&entry.id));
    let old = mods_dir.join(format!(".replaced-{}-{}", entry.id, std::process::id()));
    if target.exists() {
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(&target, &old).map_err(|e| format!("Couldn't move the old version aside: {e}"))?;
    }
    if let Err(e) = std::fs::rename(&stage, &target) {
        // (Put the old version back.)
        if old.exists() {
            let _ = std::fs::rename(&old, &target);
        }
        let _ = std::fs::remove_dir_all(&stage);
        return Err(format!("Couldn't install the mod: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    // (Marks it as the catalogue's, so mod_updates.rs checks it for newer versions; a mod the
    // player made or copied in has no marker and is never looked at.)
    let marker = serde_json::json!({"id": entry.id, "version": entry.version, "sha256": entry.sha256});
    let _ = std::fs::write(target.join(MARKER), serde_json::to_vec(&marker).unwrap_or_default());
    Ok(entry.version.clone())
}

/// In a mod folder installed from the catalogue: {id, version, sha256} of the zip it came from.
pub const MARKER: &str = ".catalog.json";

/// The mods installed from the catalogue, (id, installed version): the marker's id, when the
/// folder's mod.json still has that id (its version is the one compared).
pub fn from_catalog(mods_dir: &Path) -> Vec<(String, String)> {
    crate::modding::Catalog::scan(mods_dir).entries.into_iter().filter_map(|e| {
        let m = e.manifest.ok()?;
        let marker: serde_json::Value = serde_json::from_slice(&std::fs::read(mods_dir.join(&e.folder).join(MARKER)).ok()?).ok()?;
        (marker["id"].as_str() == Some(m.id.as_str())).then(|| (m.id.clone(), m.version.clone()))
    }).collect()
}

use std::io::Read;

/// A catalogue image in the verified cache (`<root>/cache/mod_catalog/<sha256>.png`): downloaded
/// once, kept only if its size and hash match and it's a PNG within the gallery limits.
pub fn cached_art(root: &Path, art: &Art) -> Result<PathBuf, String> {
    let dir = root.join("cache/mod_catalog");
    let path = dir.join(format!("{}.png", art.sha256));
    if std::fs::read(&path).is_ok_and(|b| verify(&b, art.size, &art.sha256).is_ok()) {
        return Ok(path);
    }
    let bytes = rrbtd6_coop::codes::https_get(&art.url, art.size)?;
    verify(&bytes, art.size, &art.sha256)?;
    let (w, h) = crate::modding::png_size(&bytes).ok_or("The image isn't a PNG")?;
    if w > crate::modding::GALLERY_SIDE || h > crate::modding::GALLERY_SIDE {
        return Err("The image is too large".into());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}.tmp", art.sha256));
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// What the background worker reports.
pub enum Done {
    Index(Result<Index, String>),
    /// (mod id, result: the installed version).
    Installed(String, Result<String, String>),
    /// (sprite name, the cached file).
    Art(String, Result<PathBuf, String>),
}

/// The catalogue's background jobs: one thread per job, results by channel.
pub struct Worker {
    tx: mpsc::Sender<Done>,
    rx: mpsc::Receiver<Done>,
    root: PathBuf,
}

impl Worker {
    pub fn new(root: &Path) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx, root: root.to_owned() }
    }
    pub fn fetch_index(&self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = rrbtd6_coop::codes::https_get(INDEX_URL, MAX_INDEX).and_then(|b| parse_index(&b));
            let _ = tx.send(Done::Index(r));
        });
    }
    pub fn install(&self, entry: CatalogMod) {
        let (tx, mods) = (self.tx.clone(), crate::modding::directory(&self.root));
        std::thread::spawn(move || {
            let r = rrbtd6_coop::codes::https_get(&entry.download, entry.size).and_then(|b| install_bytes(&mods, &entry, &b));
            let _ = tx.send(Done::Installed(entry.id.clone(), r));
        });
    }
    pub fn art(&self, sprite: String, art: Art) {
        let (tx, root) = (self.tx.clone(), self.root.clone());
        std::thread::spawn(move || {
            let r = cached_art(&root, &art);
            let _ = tx.send(Done::Art(sprite, r));
        });
    }
    pub fn poll(&self) -> Vec<Done> {
        self.rx.try_iter().collect()
    }
}

/// How a listed mod stands against the installed ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standing {
    NotInstalled,
    Installed,
    Update,
}
pub fn standing(entry: &CatalogMod, installed: &crate::modding::Catalog) -> Standing {
    match installed.entries.iter().filter_map(|e| e.manifest.as_ref().ok()).find(|m| m.id == entry.id) {
        None => Standing::NotInstalled,
        Some(m) if m.version == entry.version => Standing::Installed,
        Some(_) => Standing::Update,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn manifest(version: &str) -> String {
        format!(r#"{{"api_version":1,"id":"demo","name":"Demo","version":"{version}","author":"Me"}}"#)
    }
    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in files {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }
    fn entry(bytes: &[u8], version: &str) -> CatalogMod {
        CatalogMod { id: "demo".into(), name: "Demo".into(), version: version.into(), api_version: 1, description: String::new(), author: "Me".into(),
            folder: "demo".into(), download: "https://github.com/x/y/releases/download/v/demo.zip".into(), size: bytes.len() as u64,
            sha256: sha256_hex(bytes), tags: vec![], icon: None, gallery: vec![] }
    }
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rrbtd6-catalog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// The live catalogue end to end (network: run by hand with --ignored).
    #[test]
    #[ignore]
    fn live_catalog_lists_installs_and_caches_art() {
        let bytes = rrbtd6_coop::codes::https_get(INDEX_URL, MAX_INDEX).unwrap();
        let index = parse_index(&bytes).unwrap();
        let m = index.mods.iter().find(|m| m.id == "rusttd6-utility").expect("the Utility mod is listed").clone();
        let root = temp("live");
        let mods = crate::modding::directory(&root.join("local_extracted"));
        let zip = rrbtd6_coop::codes::https_get(&m.download, m.size).unwrap();
        assert_eq!(install_bytes(&mods, &m, &zip).unwrap(), m.version);
        let installed = crate::modding::Catalog::scan(&mods);
        assert_eq!(standing(&m, &installed), Standing::Installed);
        let manifest = installed.entries[0].manifest.as_ref().unwrap();
        assert_eq!(manifest.gallery.len(), m.gallery.len());
        for a in m.icon.iter().chain(&m.gallery) {
            let path = cached_art(&root.join("local_extracted"), a).unwrap();
            assert!(verify(&std::fs::read(path).unwrap(), a.size, &a.sha256).is_ok());
        }
        println!("{} {} installed, {} images cached", m.id, m.version, m.gallery.len() + m.icon.iter().count());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn index_parses_and_bad_entries_are_left_out() {
        let good = r#"{"id":"a","name":"A","version":"1.0.0","api_version":1,"folder":"a","download":"https://github.com/o/r/releases/download/t/a.zip","size":10,"sha256":"5267937e5b95ec25066536979fb9a24e0f2468f726142d55531d19d9a041d8a0","description":"Line1\nLine2","icon":{"url":"https://raw.githubusercontent.com/o/r/main/i.png","size":5,"sha256":"5267937e5b95ec25066536979fb9a24e0f2468f726142d55531d19d9a041d8a0"}}"#;
        let ctrl = good.replace("Line1\\nLine2", "Bad\\u0007Text").replace("\"id\":\"a\"", "\"id\":\"ctrl\"");
        let elsewhere = good.replace("\"id\":\"a\"", "\"id\":\"b\"").replace("https://github.com/", "https://evil.example/");
        let api2 = good.replace("\"id\":\"a\"", "\"id\":\"c\"").replace("\"api_version\":1", "\"api_version\":3");
        let two = good.replace("\"id\":\"a\"", "\"id\":\"d\"").replace("\"api_version\":1", "\"api_version\":2");
        let text = format!(r#"{{"index_version":1,"mods":[{good},{ctrl},{elsewhere},{api2},{two}]}}"#);
        let index = parse_index(text.as_bytes()).unwrap();
        assert_eq!(index.mods.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "d"]);
        assert!(index.mods[0].icon.is_some());
        assert!(parse_index(br#"{"index_version":2,"mods":[]}"#).is_err());
        assert!(parse_index(b"not json").is_err());
    }

    #[test]
    fn a_zip_unpacking_to_10_mib_or_more_is_refused() {
        let mods = temp("size");
        let mf = manifest("1.0.0");
        let room = MAX_UNPACKED as usize - 1 - mf.len();
        let ok = zip_of(&[("demo/mod.json", mf.as_bytes()), ("demo/assets/a/a.bin", &vec![7u8; room])]);
        assert!(ok.len() as u64 <= MAX_ZIP);
        assert_eq!(install_bytes(&mods, &entry(&ok, "1.0.0"), &ok).unwrap(), "1.0.0");
        let big = zip_of(&[("demo/mod.json", mf.as_bytes()), ("demo/assets/a/a.bin", &vec![7u8; room + 1])]);
        assert_eq!(install_bytes(&mods, &entry(&big, "1.0.0"), &big).unwrap_err(), MOD_TOO_BIG);
        let _ = std::fs::remove_dir_all(&mods);
    }

    #[test]
    fn zip_paths_stay_in_the_folder() {
        assert!(zip_path_ok("demo/mod.json", "demo"));
        assert!(zip_path_ok("demo/gallery/one.png", "demo"));
        for bad in ["mod.json", "other/mod.json", "demo/../x", "demo/a\\b", "/demo/x", "demo/C:x", "demox/mod.json"] {
            assert!(!zip_path_ok(bad, "demo"), "{bad}");
        }
    }

    #[test]
    fn install_checks_hash_paths_and_manifest_then_swaps_in() {
        let mods = temp("install");
        let z = zip_of(&[("demo/mod.json", manifest("1.0.0").as_bytes()), ("demo/icon.png", b"x")]);
        let mut wrong = entry(&z, "1.0.0");
        wrong.sha256 = "0".repeat(64);
        assert!(install_bytes(&mods, &wrong, &z).unwrap_err().contains("checksum"));
        let mut short = entry(&z, "1.0.0");
        short.size += 1;
        assert!(install_bytes(&mods, &short, &z).is_err());
        let escape = zip_of(&[("demo/mod.json", manifest("1.0.0").as_bytes()), ("demo/../evil.txt", b"x")]);
        assert!(install_bytes(&mods, &entry(&escape, "1.0.0"), &escape).unwrap_err().contains("outside"));
        let liar = zip_of(&[("demo/mod.json", manifest("9.9.9").as_bytes())]);
        assert!(install_bytes(&mods, &entry(&liar, "1.0.0"), &liar).is_err());
        assert_eq!(install_bytes(&mods, &entry(&z, "1.0.0"), &z).unwrap(), "1.0.0");
        assert!(mods.join("demo/icon.png").is_file());
        // An update replaces the copy (in whatever folder it's in), no stray folders left.
        std::fs::rename(mods.join("demo"), mods.join("my-demo")).unwrap();
        let z2 = zip_of(&[("demo/mod.json", manifest("1.1.0").as_bytes())]);
        install_bytes(&mods, &entry(&z2, "1.1.0"), &z2).unwrap();
        let installed = crate::modding::Catalog::scan(&mods);
        assert_eq!(installed.entries.len(), 1);
        assert_eq!(installed.entries[0].folder, "my-demo");
        assert_eq!(standing(&entry(&z2, "1.1.0"), &installed), Standing::Installed);
        assert_eq!(standing(&entry(&z2, "1.2.0"), &installed), Standing::Update);
        assert!(!mods.join("my-demo/icon.png").exists());
        // Only the catalogue's installs are checked for newer versions; a mod made by hand isn't.
        assert_eq!(from_catalog(&mods), vec![("demo".to_owned(), "1.1.0".to_owned())]);
        std::fs::remove_file(mods.join("my-demo").join(MARKER)).unwrap();
        assert!(from_catalog(&mods).is_empty());
        let _ = std::fs::remove_dir_all(&mods);
    }
}

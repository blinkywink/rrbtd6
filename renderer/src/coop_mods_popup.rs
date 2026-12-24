//! Not in BTD6 (DEVIATIONS.md 14): joining a private room that uses mods first shows a
//! CommonPopup listing them, asking whether to download them to play. Download keeps a copy of
//! each one the player doesn't have yet in their own mods folder (left disabled; the room uses
//! the host's copies either way) and joins; Leave leaves the room.

use crate::uitree::{block_input, draw_tree, Ctx, Node, R};
use macroquad::prelude::*;
use std::path::Path;

const LAYOUT: &str = "AnimatedObject/Layout";
/// Marks a mod folder made from a co-op room (rewritable by later rooms).
const ROOM_MARK: &str = "ROOM";
/// Popup.TransitionAnim.Scale: seconds the popup takes to scale in (as the welcome popup).
const OPEN_SECS: f64 = 0.25;

pub enum Choice {
    Download,
    Leave,
}

pub struct ModsPopup {
    node: Option<Node>,
    opened_at: Option<f64>,
    /// The room mod set (digests) the player already answered for.
    answered: Option<Vec<String>>,
    /// Every mod of the set is on the reviewed list (mods/trusted.json): download without asking.
    auto: bool,
}

/// The reviewed mods' trust keys (mods/trusted.json, built into the client so nothing can edit
/// it from outside).
pub fn trusted() -> &'static std::collections::HashSet<String> {
    static KEYS: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(include_str!("../../mods/trusted.json")).unwrap_or_default();
        v["mods"].as_array().into_iter().flatten().filter_map(|m| m["key"].as_str().map(str::to_owned)).collect()
    })
}

impl ModsPopup {
    pub fn load(prefabs: &Path) -> Self {
        let node = Node::load(&prefabs.join("CommonPopup.json")).map(|mut n| {
            for p in ["Buttons/ConfirmButton/CashInfo", "CashInfo", "UserId", "GameVersion", "Cross", "Tick", "Spinner"] {
                n.set_active(&format!("{LAYOUT}/{p}"), false);
            }
            n.hide_named(&["Jewel"]);
            if let Some(b) = n.find_mut(&format!("{LAYOUT}/Body")).and_then(|b| b.txt.as_mut()) {
                b.size = 60.0;
            }
            n.set_text(&format!("{LAYOUT}/Banner/Title"), &crate::lang::ours("This match uses mods"));
            n.set_text(&format!("{LAYOUT}/Buttons/ConfirmButton/ConfirmText"), "Download");
            n.set_text(&format!("{LAYOUT}/Buttons/CancelButton/CancelText"), "Leave");
            n
        });
        Self { node, opened_at: None, answered: None, auto: false }
    }

    pub fn is_open(&self) -> bool {
        self.opened_at.is_some() && self.node.is_some()
    }

    /// A guest in a room: opens the popup when the room's mod set is new to this player.
    /// Set once for a trusted set: the caller downloads it.
    pub fn take_auto(&mut self) -> bool {
        std::mem::take(&mut self.auto)
    }

    pub fn offer(&mut self, mods: &[rrbtd6_coop::ModPackage]) {
        if mods.is_empty() || self.is_open() {
            return;
        }
        let set: Vec<String> = mods.iter().map(|m| m.digest.clone()).collect();
        if self.answered.as_ref() == Some(&set) {
            return;
        }
        // (Reviewed mods, every one of them: no question.)
        if mods.iter().all(|m| trusted().contains(&m.trust_key())) {
            self.answered = Some(set);
            self.auto = true;
            return;
        }
        let names: Vec<String> = mods.iter().map(|m| {
            let name = serde_json::from_str::<serde_json::Value>(&m.manifest).ok()
                .and_then(|v| v["name"].as_str().map(str::to_owned)).unwrap_or_else(|| m.id.clone());
            format!("{name} ({})", m.version)
        }).collect();
        let body = format!("{}\n{}\n\n{}", crate::lang::ours("The host is using these mods:"), names.join("\n"), crate::lang::ours("Download them to play?"));
        if let Some(n) = self.node.as_mut() {
            n.set_text(&format!("{LAYOUT}/Body"), &body);
        }
        self.answered = Some(set);
        self.opened_at = Some(get_time());
    }

    /// Forgets the last answer (leaving a room, or a new room).
    pub fn reset(&mut self) {
        self.answered = None;
        self.opened_at = None;
    }

    /// Keeps a copy of each room mod the player doesn't have yet in their mods folder (marked
    /// with a ROOM file: a room may later update it), and lists the art files and pictures still
    /// to fetch from the host. A mod of the player's own with different art is left alone: an
    /// error (its own pictures are kept and nothing is fetched for them).
    pub fn download(root: &Path, mods: &[rrbtd6_coop::ModPackage]) -> Result<Vec<rrbtd6_coop::AssetFile>, String> {
        let dir = crate::modding::directory(root);
        for m in mods {
            // Package IDs are validated (lowercase letters, digits, ._-), so this stays inside mods/.
            let folder = dir.join(&m.id);
            if !folder.exists() {
                std::fs::create_dir_all(&folder).map_err(|e| format!("Cannot create mods/{}: {}", m.id, e.kind()))?;
                let _ = crate::save_file::write(&folder.join("mod.json"), m.manifest.as_bytes());
                let _ = std::fs::write(folder.join(ROOM_MARK), "Downloaded from a co-op room.\n");
            }
            let own = !folder.join(ROOM_MARK).is_file();
            if !own {
                let _ = crate::save_file::write(&folder.join("mod.json"), m.manifest.as_bytes());
            }
            for f in &m.assets {
                let path = folder.join(&f.path);
                if Self::have(&path, f) {
                    continue;
                }
                if own {
                    return Err(format!("Your copy of {} has different files from the host's; update it to join", m.id));
                }
                if f.size == 0 {
                    std::fs::create_dir_all(path.parent().unwrap_or(&folder)).and_then(|_| std::fs::write(&path, b"")).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(Self::missing(root, mods))
    }

    /// The room's art files this player doesn't have (by size; downloads are hash-checked), and
    /// its pictures, unless the mod is the player's own (only room folders take them).
    pub fn missing(root: &Path, mods: &[rrbtd6_coop::ModPackage]) -> Vec<rrbtd6_coop::AssetFile> {
        let dir = crate::modding::directory(root);
        mods.iter().flat_map(|m| {
            let folder = dir.join(&m.id);
            let own = folder.exists() && !folder.join(ROOM_MARK).is_file();
            let images = m.images.iter().filter(move |_| !own);
            m.assets.iter().chain(images).filter(|f| !Self::have(&folder.join(&f.path), f)).cloned().collect::<Vec<_>>()
        }).collect()
    }

    fn have(path: &Path, f: &rrbtd6_coop::AssetFile) -> bool {
        std::fs::metadata(path).is_ok_and(|m| m.len() == f.size)
    }

    /// A downloaded art file (already checked against its hash): written wherever the room lists
    /// it, into room-downloaded mod folders only.
    pub fn save(root: &Path, mods: &[rrbtd6_coop::ModPackage], digest: &str, bytes: &[u8]) -> Result<(), String> {
        let dir = crate::modding::directory(root);
        // (Checked again here, where it is written: the bytes are the listed file, and no link in
        // the mod's folder leads the write out of it.)
        if rrbtd6_coop::pictures::digest(bytes) != digest {
            return Err("A mod file didn't match its hash".into());
        }
        for m in mods.iter().filter(|m| dir.join(&m.id).join(ROOM_MARK).is_file()) {
            for f in m.assets.iter().chain(&m.images).filter(|f| f.digest == digest) {
                if f.size != bytes.len() as u64 {
                    return Err(format!("Cannot save {}: wrong size", f.path));
                }
                if !crate::mod_unpack::no_links_below(&dir.join(&m.id), &f.path) {
                    return Err(format!("Cannot save {}: the mod's folder has a link in the way", f.path));
                }
            }
        }
        for m in mods {
            let folder = dir.join(&m.id);
            if !folder.join(ROOM_MARK).is_file() {
                continue;
            }
            let art = m.assets.iter().filter(|f| rrbtd6_coop::mods::asset_path_ok(&f.path));
            let pictures = m.images.iter().filter(|f| rrbtd6_coop::mods::image_path_ok(&f.path));
            for f in art.chain(pictures).filter(|f| f.digest == digest) {
                let path = folder.join(&f.path);
                crate::save_file::write(&path, bytes).map_err(|e| format!("Cannot save {}: {}", f.path, e.kind()))?;
            }
        }
        Ok(())
    }

    /// Draws the popup over the dimmed screen; the player's answer on the frame it is given.
    pub fn draw(&mut self, full: R, ctx: &mut Ctx) -> Option<Choice> {
        let opened = self.opened_at?;
        let n = self.node.as_mut()?;
        let k = ((get_time() - opened) / OPEN_SECS).clamp(0.0, 1.0) as f32;
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.5 * k));
        let back = 1.70158;
        let e = 1.0 + (back + 1.0) * (k - 1.0).powi(3) + back * (k - 1.0).powi(2);
        if let Some(a) = n.find_mut("AnimatedObject") {
            a.rt.scale = vec2(e, e);
        }
        block_input(false);
        crate::controller::curtain();
        draw_tree(n, full, ctx);
        let choice = if k < 1.0 {
            None
        } else if n.clicked(&format!("{LAYOUT}/Buttons/ConfirmButton")) || is_key_pressed(KeyCode::Enter) {
            Some(Choice::Download)
        } else if n.clicked(&format!("{LAYOUT}/Buttons/CancelButton")) || is_key_pressed(KeyCode::Escape) {
            Some(Choice::Leave)
        } else {
            None
        };
        if choice.is_some() {
            self.opened_at = None;
        }
        block_input(choice.is_none());
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::ModsPopup;

    fn fresh(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rrbtd6-room-art-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data/game")).unwrap();
        // room_packages checks the mods against the base game data.
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../local_extracted/game/game.json");
        std::fs::copy(base, dir.join("data/game/game.json")).unwrap();
        dir.join("data")
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn room_art_is_listed_fetched_and_saved_into_room_folders_only() {
        let host = fresh("host");
        let folder = crate::modding::directory(&host).join("example");
        std::fs::create_dir_all(folder.join("assets/robot")).unwrap();
        std::fs::write(folder.join("mod.json"), r#"{"api_version":1,"id":"example","name":"Example","version":"1"}"#).unwrap();
        std::fs::write(folder.join("assets/robot/meta.json"), b"{}").unwrap();
        std::fs::write(folder.join("assets/robot/mesh.bin"), vec![7u8; 100_000]).unwrap();
        let (mods, store) = crate::modding::room_packages_with_assets(&host, &["example".into()]).unwrap();
        assert_eq!(mods[0].assets.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["assets/robot/mesh.bin", "assets/robot/meta.json"]);
        // A guest without the mod: a marked copy, then each file as it arrives.
        let guest = fresh("guest");
        let wanted = ModsPopup::download(&guest, &mods).unwrap();
        assert_eq!(wanted.len(), 2);
        for f in &wanted {
            ModsPopup::save(&guest, &mods, &f.digest, &store[&f.digest]).unwrap();
        }
        assert!(ModsPopup::missing(&guest, &mods).is_empty());
        assert_eq!(std::fs::read(crate::modding::directory(&guest).join("example/assets/robot/mesh.bin")).unwrap().len(), 100_000);
        // A guest whose own copy differs is told so, and their files are left alone.
        let other = fresh("other");
        let own = crate::modding::directory(&other).join("example/assets/robot");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("meta.json"), b"{\"mine\":1}").unwrap();
        assert!(ModsPopup::download(&other, &mods).is_err());
        ModsPopup::save(&other, &mods, &mods[0].assets[1].digest, b"{}").unwrap();
        assert_eq!(std::fs::read(own.join("meta.json")).unwrap(), b"{\"mine\":1}");
        for d in [host, guest, other] {
            let _ = std::fs::remove_dir_all(d.parent().unwrap());
        }
    }

    /// A PNG header (and padding) of this size.
    fn png(w: u32, h: u32, len: usize) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.resize(len, 0);
        b
    }

    #[test]
    #[cfg_attr(not(rrbtd6_game_data), ignore = "needs local_extracted/game/game.json (run setup)")]
    fn room_pictures_travel_hash_checked_within_the_mods_page_limits() {
        let host = fresh("pics-host");
        let folder = crate::modding::directory(&host).join("example");
        std::fs::create_dir_all(folder.join("gallery")).unwrap();
        std::fs::write(folder.join("mod.json"), r#"{"api_version":1,"id":"example","name":"Example","version":"1","gallery":["gallery/one.png","gallery/big.png","gallery/missing.png"]}"#).unwrap();
        std::fs::write(folder.join("icon.png"), png(256, 256, 2000)).unwrap();
        std::fs::write(folder.join("gallery/one.png"), png(1920, 1080, 50_000)).unwrap();
        // Over the gallery's 2048 px: the Mods page wouldn't show it, so the room doesn't send it.
        std::fs::write(folder.join("gallery/big.png"), png(4096, 100, 100)).unwrap();
        let (mods, store) = crate::modding::room_packages_with_assets(&host, &["example".into()]).unwrap();
        assert!(mods[0].assets.is_empty());
        assert_eq!(mods[0].images.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["icon.png", "gallery/one.png"]);
        rrbtd6_coop::mods::validate(&mods).unwrap();
        // The guest fetches them into the room folder, where the room's Mods page reads them.
        let guest = fresh("pics-guest");
        let wanted = ModsPopup::download(&guest, &mods).unwrap();
        assert_eq!(wanted.len(), 2);
        for f in &wanted {
            ModsPopup::save(&guest, &mods, &f.digest, &store[&f.digest]).unwrap();
        }
        assert!(ModsPopup::missing(&guest, &mods).is_empty());
        let dir = crate::modding::directory(&guest).join("example");
        assert!(crate::modding::mod_png(&dir, "icon.png", 1024 * 1024, 512).is_some());
        assert!(crate::modding::mod_png(&dir, "gallery/one.png", crate::modding::GALLERY_BYTES, crate::modding::GALLERY_SIDE).is_some());
        // A player's own copy keeps its pictures, and isn't asked for the room's.
        let other = fresh("pics-other");
        let own = crate::modding::directory(&other).join("example");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join("icon.png"), png(64, 64, 100)).unwrap();
        assert!(ModsPopup::download(&other, &mods).unwrap().is_empty());
        ModsPopup::save(&other, &mods, &mods[0].images[0].digest, &store[&mods[0].images[0].digest]).unwrap();
        assert_eq!(std::fs::read(own.join("icon.png")).unwrap().len(), 100);
        // An oversized icon (over 1 MiB) stays home.
        std::fs::write(folder.join("icon.png"), png(256, 256, 1024 * 1024 + 1)).unwrap();
        let (mods, _) = crate::modding::room_packages_with_assets(&host, &["example".into()]).unwrap();
        assert_eq!(mods[0].images.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["gallery/one.png"]);
        for d in [host, guest, other] {
            let _ = std::fs::remove_dir_all(d.parent().unwrap());
        }
    }
}

#[cfg(test)]
mod trust_tests {
    #[test]
    fn trusted_list_is_well_formed_and_a_changed_file_breaks_trust() {
        let v: serde_json::Value = serde_json::from_str(include_str!("../../mods/trusted.json")).unwrap();
        for m in v["mods"].as_array().unwrap() {
            assert!(m["id"].is_string() && m["version"].is_string() && m["key"].as_str().is_some_and(|k| k.len() == 64));
        }
        let mut p = rrbtd6_coop::ModPackage::new(r#"{"api_version":1,"id":"t","name":"T","version":"1.0.0"}"#.into()).unwrap();
        let key = p.trust_key();
        p.assets.push(rrbtd6_coop::AssetFile { path: "assets/a/b.png".into(), size: 1, digest: "00".into() });
        assert_ne!(p.trust_key(), key, "an added art file makes a new key");
    }

    /// Prints the trust keys of the mods shipped in mods/ (for mods/trusted.json).
    #[test]
    #[ignore]
    fn print_trusted_keys() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../local_extracted"));
        let dir = crate::modding::directory(root);
        for e in std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().join("mod.json").is_file()) {
            let id = e.file_name().to_string_lossy().to_string();
            if let Ok(p) = crate::modding::room_packages(root, std::slice::from_ref(&id)) {
                for m in p {
                    println!("{{\"id\": \"{}\", \"version\": \"{}\", \"key\": \"{}\"}}", m.id, m.version, m.trust_key());
                }
            }
        }
    }
}

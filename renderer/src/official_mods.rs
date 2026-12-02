//! Mods made with BTD6's own Mod Editor (58.0's Creator Hub), imported as ordinary content mods.
//!
//! tools/assets/official_mods.py does the work (docs/dev/OFFICIAL_MODS.md): it reads the packages
//! BTD6 saved in its persistent data folder, applies what it can reproduce exactly to the decoded
//! game model, and writes each as mods/btd6-<id>/mod.json, which the Mods screen lists and toggles
//! like any other mod. This runs it in the background (the launcher's Python, as the Monkey
//! Knowledge build does) when there is something to read; unchanged packages are skipped quickly.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static RUNNING: AtomicBool = AtomicBool::new(false);
/// An import was asked for while one ran: run again when it ends (a mod added meanwhile).
static AGAIN: AtomicBool = AtomicBool::new(false);
/// Imports finished so far (the Mods screen rescans when this changes).
static FINISHED: AtomicU64 = AtomicU64::new(0);

/// How many imports have finished (changes when new results are on disk).
pub fn finished() -> u64 { FINISHED.load(Ordering::SeqCst) }
/// Whether an import is running now.
pub fn running() -> bool { RUNNING.load(Ordering::SeqCst) }

/// BTD6's persistent data folder (Application.persistentDataPath; BTD6_SAVE_DIR overrides).
fn save_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("BTD6_SAVE_DIR") {
        return Some(PathBuf::from(dir));
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(home).join("AppData/LocalLow/Ninja Kiwi/BloonsTD6"))
}

/// The folders holding the game's mod packages: the player's drafts (PlayerCreations_<player id>)
/// and mods added from the Content Browser (Mods/ContentData).
pub fn sources(save: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(save).into_iter().flatten().flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("PlayerCreations_") && e.path().is_dir())
        .map(|e| e.path()).collect();
    out.sort();
    let added = save.join("Mods").join("ContentData");
    if added.is_dir() {
        out.push(added);
    }
    out
}

/// Whether an import can do anything: 58.0 game data (its guid table) and at least one source
/// folder (BTD6's, or the Community tab's downloads in <install>/mods_btd6_community), or
/// generated folders left to remove.
pub fn worth_running(root: &Path, save: &Path) -> bool {
    root.join("game_model/sim_guids.bytes").is_file()
        && (!sources(save).is_empty() || crate::community_mods::has_files(root)
            || crate::modding::directory(root).join(".btd6_official_import.json").is_file())
}

/// Starts one import in the background (none while one runs). Its mods show after Reload Mods.
pub fn refresh_in_background(root: &Path) {
    let Some(save) = save_dir() else { return };
    let install = root.parent().map(Path::to_path_buf).unwrap_or_default();
    let script = install.join("tools/assets/official_mods.py");
    if !script.is_file() || !worth_running(root, &save) {
        return;
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        AGAIN.store(true, Ordering::SeqCst);
        return;
    }
    let python = [install.join("python/python.exe"), install.join("tools/.venv/Scripts/python.exe"), install.join("python/bin/python3")]
        .into_iter().find(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("python"));
    let root = root.to_path_buf();
    let rerun = root.clone();
    std::thread::spawn(move || {
        let mut cmd = std::process::Command::new(&python);
        // (No console window: CREATE_NO_WINDOW.)
        #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
        let ok = cmd.arg("-I").arg(&script).arg("import").arg(&root).env("BTD6_SAVE_DIR", &save)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        eprintln!("BTD6 Mod Editor mods imported: {ok}");
        RUNNING.store(false, Ordering::SeqCst);
        FINISHED.fetch_add(1, Ordering::SeqCst);
        if AGAIN.swap(false, Ordering::SeqCst) {
            refresh_in_background(&rerun);
        }
    });
}

/// A BTD6 Mod Editor mod the last import left out: its name and why (the Mods screen shows it greyed).
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped { pub source: String, pub name: String, pub why: Vec<String> }

/// The packages the last import couldn't convert yet (mods/.btd6_official_import.json).
pub fn skipped(mods_dir: &Path) -> Vec<Skipped> {
    let Ok(text) = std::fs::read_to_string(mods_dir.join(".btd6_official_import.json")) else { return Vec::new() };
    let Ok(report) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    report["skipped"].as_array().into_iter().flatten().filter_map(|s| {
        let source = s["source"].as_str()?.to_owned();
        let name = s["name"].as_str().map(str::to_owned).unwrap_or_else(|| {
            Path::new(&source).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        });
        let why = s["why"].as_array().into_iter().flatten().filter_map(|w| w.as_str().map(str::to_owned)).collect();
        Some(Skipped { source, name, why })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_import_report_lists_left_out_mods() {
        let dir = std::env::temp_dir().join(format!("rrbtd6_official_report_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(skipped(&dir).is_empty());
        std::fs::write(dir.join(".btd6_official_import.json"), serde_json::json!({"imported": [], "skipped": [
            {"source": "C:/saves/PlayerCreations_1/abc", "name": "Fast Darts", "why": ["modifier rules (x) aren't supported yet"]},
            {"source": "C:/saves/Mods/ContentData/def", "why": ["bad CRC - expected 00000000"]}]}).to_string()).unwrap();
        let s = skipped(&dir);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "Fast Darts");
        assert_eq!(s[0].why, vec!["modifier rules (x) aren't supported yet".to_owned()]);
        assert_eq!(s[1].name, "def");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sources_are_the_drafts_and_added_mods_folders() {
        let dir = std::env::temp_dir().join(format!("rrbtd6_official_sources_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("PlayerCreations_b")).unwrap();
        std::fs::create_dir_all(dir.join("PlayerCreations_a")).unwrap();
        std::fs::create_dir_all(dir.join("PlayerSharing")).unwrap();
        std::fs::write(dir.join("PlayerCreations_file"), b"x").unwrap();
        assert_eq!(sources(&dir), vec![dir.join("PlayerCreations_a"), dir.join("PlayerCreations_b")]);
        std::fs::create_dir_all(dir.join("Mods/ContentData")).unwrap();
        assert_eq!(sources(&dir).last(), Some(&dir.join("Mods").join("ContentData")));
        // Without 58.0 data (no guid table) nothing runs.
        let root = dir.join("install/local_extracted");
        std::fs::create_dir_all(root.join("game_model")).unwrap();
        assert!(!worth_running(&root, &dir));
        std::fs::write(root.join("game_model/sim_guids.bytes"), b"").unwrap();
        assert!(worth_running(&root, &dir));
        assert!(!worth_running(&root, &dir.join("missing")));
        // A code the Community tab downloaded is a source too (<install>/mods_btd6_community).
        std::fs::create_dir_all(dir.join("install/mods_btd6_community")).unwrap();
        std::fs::write(dir.join("install/mods_btd6_community/notes.txt"), b"x").unwrap();
        assert!(!worth_running(&root, &dir.join("missing")));
        std::fs::write(dir.join("install/mods_btd6_community/ABCDEFG.json"), b"{}").unwrap();
        assert!(worth_running(&root, &dir.join("missing")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

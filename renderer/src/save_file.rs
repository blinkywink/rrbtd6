//! Saving and loading the small files the game keeps for the player (favourites, mod update
//! state, the co-op rejoin ticket, catalog markers and caches).
//!
//! `write` never leaves half a file under the real name: the bytes go to `<name>.tmp` beside it,
//! are flushed to the disk, and the temporary file is renamed over the real one (an atomic
//! replace on Windows, macOS and Linux). A save cut short by a crash, a power cut or a full disk
//! leaves the previous file as it was.
//!
//! `load_json` reads such a file back. A missing file is simply nothing saved yet. A file that
//! can't be parsed (empty, cut short, garbage) is kept as `<name>.damaged.<ext>` so nothing the
//! player had is thrown away, and the caller starts from its defaults: never a crash.
//!
//! settings.json, local-profile.json and tower-xp.json have their own recovery with backups
//! (settings_recovery.rs, local_profile.rs, tower_xp.rs); this is for the other files.

use std::io::Write;
use std::path::{Path, PathBuf};

/// `<name>.tmp` beside `path` (settings.json -> settings.json.tmp).
fn temporary(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// `<stem>.damaged.<ext>` beside `path` (favourites.json -> favourites.damaged.json).
pub fn damaged_copy(path: &Path) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    match path.extension() {
        Some(ext) => path.with_file_name(format!("{stem}.damaged.{}", ext.to_string_lossy())),
        None => path.with_file_name(format!("{stem}.damaged")),
    }
}

/// Puts `bytes` at `path` in one step (see the module comment). Creates the folder if needed.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = temporary(path);
    let written = (|| {
        let mut out = std::fs::File::create(&tmp)?;
        out.write_all(bytes)?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// `value` as JSON, through `write`.
pub fn write_json<T: serde::Serialize + ?Sized>(path: &Path, value: &T) -> std::io::Result<()> {
    write(path, &serde_json::to_vec(value).map_err(std::io::Error::other)?)
}

/// What was saved at `path`, or None when nothing usable was: missing, unreadable, or damaged.
/// A damaged file is moved aside to `damaged_copy(path)` (replacing an older damaged copy), so the
/// next save doesn't overwrite what the player had and the file can be looked at or mended.
pub fn load_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(value) => Some(value),
        Err(error) => {
            let kept = damaged_copy(path);
            let _ = std::fs::remove_file(&kept);
            if std::fs::rename(path, &kept).is_ok() {
                eprintln!("{} is damaged ({error}); starting from defaults. The damaged file is kept as {}.",
                    path.display(), kept.file_name().unwrap_or_default().to_string_lossy());
            }
            None
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A fresh empty folder for one test.
    pub(crate) fn folder(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("rrbtd6-save-{name}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Every way a save can be found damaged after a crash: empty, cut short, not JSON, not text.
    pub(crate) const DAMAGE: [&[u8]; 5] = [b"", b"{\"mods\":{\"AB", b"<html>", b"\xff\xfe\x00\x01", b"nul\0l"];

    /// Makes `path` behave as a full disk: a link to Linux's /dev/full, which takes no bytes, so a
    /// write there fails with "no space left on device" as a real full disk would. False where
    /// that isn't possible (the test then checks nothing).
    pub(crate) fn full_disk(path: &Path) -> bool {
        #[cfg(target_os = "linux")]
        {
            Path::new("/dev/full").exists() && std::os::unix::fs::symlink("/dev/full", path).is_ok()
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = path;
            false
        }
    }

    #[test]
    fn a_full_disk_keeps_the_old_file() {
        let dir = folder("full");
        let path = dir.join("state.json");
        write(&path, b"{\"kept\":true}").unwrap();
        if !full_disk(&temporary(&path)) {
            return;
        }
        let error = write(&path, b"{\"lost\":true}").unwrap_err();
        assert_eq!(error.raw_os_error(), Some(28), "ENOSPC: {error}");
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"kept\":true}");
        assert!(std::fs::symlink_metadata(temporary(&path)).is_err(), "the failed temporary file is gone");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_of_the_side_files() {
        assert_eq!(temporary(Path::new("a/favourites.json")), Path::new("a/favourites.json.tmp"));
        assert_eq!(damaged_copy(Path::new("a/favourites.json")), Path::new("a/favourites.damaged.json"));
        assert_eq!(damaged_copy(Path::new("a/ticket")), Path::new("a/ticket.damaged"));
    }

    #[test]
    fn a_write_replaces_the_whole_file_and_leaves_no_temporary_file() {
        let dir = folder("write");
        let path = dir.join("nested/state.json");
        write(&path, b"{\"first\":1}").unwrap();
        write(&path, b"{}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{}");
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "only the file itself");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_write_that_fails_leaves_the_old_file_untouched() {
        let dir = folder("fail");
        let path = dir.join("state.json");
        write(&path, b"{\"kept\":true}").unwrap();
        // The temporary file's name is taken by a folder: the write can't even start.
        std::fs::create_dir(temporary(&path)).unwrap();
        assert!(write(&path, b"{\"lost\":true}").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"kept\":true}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_save_cut_short_before_the_rename_is_never_read() {
        let dir = folder("cut");
        let path = dir.join("state.json");
        write_json(&path, &serde_json::json!({"n": 1})).unwrap();
        // A crash mid-save leaves only the temporary file half written.
        std::fs::write(temporary(&path), b"{\"n\":").unwrap();
        assert_eq!(load_json::<serde_json::Value>(&path), Some(serde_json::json!({"n": 1})));
        // The next save replaces the leftover.
        write_json(&path, &serde_json::json!({"n": 2})).unwrap();
        assert_eq!(load_json::<serde_json::Value>(&path), Some(serde_json::json!({"n": 2})));
        assert!(!temporary(&path).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_file_gives_defaults_and_is_kept_aside() {
        let dir = folder("damaged");
        let path = dir.join("state.json");
        assert_eq!(load_json::<serde_json::Value>(&path), None, "nothing saved yet");
        for damage in DAMAGE {
            std::fs::write(&path, damage).unwrap();
            assert_eq!(load_json::<serde_json::Value>(&path), None, "{damage:?}");
            assert!(!path.exists());
            assert_eq!(std::fs::read(damaged_copy(&path)).unwrap(), damage, "the damaged bytes are kept");
        }
        // A good file of the wrong shape is damage too for a typed reader.
        std::fs::write(&path, b"[1,2]").unwrap();
        assert_eq!(load_json::<std::collections::BTreeMap<String, u32>>(&path), None);
        assert_eq!(std::fs::read(damaged_copy(&path)).unwrap(), b"[1,2]");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

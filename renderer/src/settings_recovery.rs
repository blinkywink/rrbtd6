//! settings.json that survives a bad save. Every reader treats a file it can't read as "no
//! settings", and the next change is then saved over it, so one cut-short write (power loss, a
//! full disk, a crash mid-save) used to cost every preference: mods, hotkeys, hero, volumes.
//!
//! At launch, before anything reads the file: a readable settings.json is copied to
//! settings.backup.json; an unreadable one is kept as settings.damaged.json and replaced by the
//! newest readable copy (an unfinished save's settings.json.tmp, or the backup). Saves go through
//! a temporary file that is on disk before it takes the real one's place.
use serde_json::Value;
use std::path::{Path, PathBuf};

const BACKUP: &str = "settings.backup.json";
const DAMAGED: &str = "settings.damaged.json";

/// What `startup` found.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Outcome {
    /// No settings.json (a new install, or the player removed it to start over): left that way.
    Missing,
    /// Readable; the backup now matches it.
    Good,
    /// Unreadable, and replaced by the named copy.
    Restored(&'static str),
    /// Unreadable with no readable copy: the game goes on with default settings.
    Defaults,
    /// The file couldn't be looked at (no permission, a folder in its place): nothing changed.
    Unreadable,
}

/// The settings in `bytes`: a JSON object, anything else (empty, cut short, not text, a JSON
/// list or number) is damage.
fn parse(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(bytes).ok().filter(Value::is_object)
}

fn temporary(path: &Path) -> PathBuf {
    path.with_extension("json.tmp")
}

/// Puts `bytes` at `path` in one step: written to a temporary file beside it and flushed to the
/// disk first, so a write cut short never leaves half a file under the real name.
fn replace(path: &Path, tmp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let written = (|| {
        let mut out = std::fs::File::create(tmp)?;
        out.write_all(bytes)?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    written
}

/// Saves the whole settings object to `path` (settings.json). Only an object is ever written.
pub fn write(path: &Path, settings: &Value) -> std::io::Result<()> {
    if !settings.is_object() {
        return Err(std::io::Error::other("settings must be a JSON object"));
    }
    replace(path, &temporary(path), settings.to_string().as_bytes())
}

/// At launch, before the first read of settings.json at `path`.
pub fn startup(path: &Path) -> Outcome {
    let outcome = check(path);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match outcome {
        Outcome::Restored(from) => eprintln!("{name} is damaged; settings restored from {from}. The damaged file is kept as {DAMAGED}."),
        Outcome::Defaults => eprintln!("{name} is damaged and there is no readable copy; using default settings. The damaged file is kept as {DAMAGED}."),
        Outcome::Unreadable => eprintln!("{name} can't be opened; using default settings."),
        Outcome::Missing | Outcome::Good => {}
    }
    outcome
}

fn check(path: &Path) -> Outcome {
    let backup = path.with_file_name(BACKUP);
    let tmp = temporary(path);
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Outcome::Missing,
        Err(_) => return Outcome::Unreadable,
    };
    if parse(&bytes).is_some() {
        // (Its own temporary name: an unfinished save's settings.json.tmp is not ours to remove.)
        if std::fs::read(&backup).ok().as_deref() != Some(&bytes[..]) {
            let _ = replace(&backup, &backup.with_extension("json.tmp"), &bytes);
        }
        return Outcome::Good;
    }
    // (Copied, not moved: if nothing below works the file is still where every reader expects one.)
    let _ = std::fs::copy(path, path.with_file_name(DAMAGED));
    // The newer of the two copies first: a whole settings.json.tmp is a save that was complete
    // but never took the file's place; one older than the backup is a leftover from long ago.
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let mut copies = [(tmp.clone(), "settings.json.tmp"), (backup.clone(), BACKUP)];
    if modified(&tmp) < modified(&backup) {
        copies.swap(0, 1);
    }
    for (copy, label) in &copies {
        let Some(good) = std::fs::read(copy).ok().filter(|b| parse(b).is_some()) else { continue };
        // (Through a third name: `copy` may itself be settings.json.tmp.)
        if replace(path, &path.with_extension("json.restore"), &good).is_ok() {
            return Outcome::Restored(label);
        }
    }
    Outcome::Defaults
}

#[cfg(test)]
mod tests {
    use super::{startup, write, Outcome};
    use serde_json::{json, Value};
    use std::path::PathBuf;

    const GOOD: &str = r#"{"hero":"Quincy","mods":["practice-start"],"volumes":[1.0,0.5,0.25]}"#;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("rrbtd6-settings-{name}-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        root
    }
    fn read(path: &std::path::Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }
    /// What the game's readers see: an object, or nothing.
    fn settings(root: &std::path::Path) -> Value {
        crate::read_settings(root)
    }

    #[test]
    fn a_full_disk_mid_save_keeps_the_old_settings() {
        let root = folder("full");
        let path = root.join("settings.json");
        write(&path, &serde_json::from_str(GOOD).unwrap()).unwrap();
        if !crate::save_file::tests::full_disk(&root.join("settings.json.tmp")) {
            return;
        }
        assert!(write(&path, &json!({"hero": "Lost"})).is_err());
        assert_eq!(read(&path), serde_json::from_str::<Value>(GOOD).unwrap());
        assert!(std::fs::symlink_metadata(root.join("settings.json.tmp")).is_err(), "no temporary file left");
        // The next start finds the settings whole.
        assert_eq!(startup(&path), Outcome::Good);
        assert_eq!(settings(&root)["hero"], "Quincy");
    }

    #[test]
    fn a_full_disk_while_backing_up_keeps_the_old_backup() {
        let root = folder("full-backup");
        let path = root.join("settings.json");
        std::fs::write(&path, GOOD).unwrap();
        assert_eq!(startup(&path), Outcome::Good);
        std::fs::write(&path, r#"{"hero":"Newer"}"#).unwrap();
        if !crate::save_file::tests::full_disk(&root.join("settings.backup.json.tmp")) {
            return;
        }
        // The backup can't be refreshed: the start still goes on, and the old backup stays whole.
        assert_eq!(startup(&path), Outcome::Good);
        assert_eq!(read(&root.join("settings.backup.json"))["hero"], "Quincy");
        // Then settings.json is damaged: the whole (older) backup is what comes back.
        std::fs::write(&path, b"{\"hero\":\"Ne").unwrap();
        assert_eq!(startup(&path), Outcome::Restored("settings.backup.json"));
        assert_eq!(settings(&root)["hero"], "Quincy");
    }

    #[test]
    fn a_new_install_stays_without_a_settings_file() {
        let root = folder("missing");
        assert_eq!(startup(&root.join("settings.json")), Outcome::Missing);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    }

    #[test]
    fn a_removed_settings_file_is_not_brought_back_from_the_backup() {
        // Deleting settings.json is how a player starts over.
        let root = folder("removed");
        std::fs::write(root.join("settings.backup.json"), GOOD).unwrap();
        assert_eq!(startup(&root.join("settings.json")), Outcome::Missing);
        assert!(!root.join("settings.json").exists());
    }

    #[test]
    fn a_readable_file_is_backed_up_and_left_alone() {
        let root = folder("good");
        let path = root.join("settings.json");
        std::fs::write(&path, GOOD).unwrap();
        assert_eq!(startup(&path), Outcome::Good);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), GOOD);
        assert_eq!(std::fs::read_to_string(root.join("settings.backup.json")).unwrap(), GOOD);
        assert!(!root.join("settings.damaged.json").exists());
        // A second launch with nothing changed writes nothing new.
        assert_eq!(startup(&path), Outcome::Good);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
    }

    #[test]
    fn every_kind_of_damage_is_restored_from_the_backup() {
        let cut_short = &GOOD.as_bytes()[..GOOD.len() / 2];
        let zeroes = vec![0u8; 4096];
        let cases: [(&str, &[u8]); 8] = [
            ("empty", b""),
            ("cut-short", cut_short),
            ("zeroes", &zeroes),
            ("not-text", &[0xff, 0xfe, 0x00, 0x7b]),
            ("words", b"preferences"),
            ("list", b"[1,2,3]"),
            ("null", b"null"),
            ("two-objects", br#"{"hero":"Quincy"}{"hero":"Gwendolin"}"#),
        ];
        for (name, damage) in cases {
            let root = folder(name);
            let path = root.join("settings.json");
            std::fs::write(&path, GOOD).unwrap();
            assert_eq!(startup(&path), Outcome::Good, "{name}");
            std::fs::write(&path, damage).unwrap();
            assert!(settings(&root).as_object().unwrap().is_empty(), "{name}: the game reads the damaged file as no settings");
            assert_eq!(startup(&path), Outcome::Restored("settings.backup.json"), "{name}");
            assert_eq!(settings(&root), read(&root.join("settings.backup.json")), "{name}");
            assert_eq!(settings(&root)["hero"], "Quincy", "{name}");
            assert_eq!(std::fs::read(root.join("settings.damaged.json")).unwrap(), damage, "{name}: the damaged file is kept");
        }
    }

    #[test]
    fn a_damaged_file_never_replaces_the_backup() {
        let root = folder("keeps-backup");
        let path = root.join("settings.json");
        std::fs::write(root.join("settings.backup.json"), GOOD).unwrap();
        std::fs::write(&path, b"{\"hero\":").unwrap();
        startup(&path);
        assert_eq!(std::fs::read_to_string(root.join("settings.backup.json")).unwrap(), GOOD);
        // And the launch after that is an ordinary one.
        assert_eq!(startup(&path), Outcome::Good);
        assert_eq!(std::fs::read_to_string(root.join("settings.backup.json")).unwrap(), GOOD);
    }

    #[test]
    fn an_unfinished_save_newer_than_the_backup_is_used_first() {
        let root = folder("tmp-newer");
        let path = root.join("settings.json");
        std::fs::write(root.join("settings.backup.json"), GOOD).unwrap();
        let newer = std::fs::File::create(root.join("settings.json.tmp")).unwrap();
        std::io::Write::write_all(&mut &newer, br#"{"hero":"Gwendolin"}"#).unwrap();
        newer.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
        drop(newer);
        std::fs::write(&path, b"").unwrap();
        assert_eq!(startup(&path), Outcome::Restored("settings.json.tmp"));
        assert_eq!(settings(&root)["hero"], "Gwendolin");
    }

    #[test]
    fn an_old_or_cut_short_unfinished_save_loses_to_the_backup() {
        for (name, tmp) in [("tmp-older", &br#"{"hero":"Gwendolin"}"#[..]), ("tmp-cut", &br#"{"hero":"Gwen"#[..])] {
            let root = folder(name);
            let path = root.join("settings.json");
            let old = std::fs::File::create(root.join("settings.json.tmp")).unwrap();
            std::io::Write::write_all(&mut &old, tmp).unwrap();
            // (The cut-short one is newer than the backup and still not used.)
            let age = if name == "tmp-older" { std::time::SystemTime::now() - std::time::Duration::from_secs(3600) } else { std::time::SystemTime::now() + std::time::Duration::from_secs(60) };
            old.set_modified(age).unwrap();
            drop(old);
            std::fs::write(root.join("settings.backup.json"), GOOD).unwrap();
            std::fs::write(&path, b"{").unwrap();
            assert_eq!(startup(&path), Outcome::Restored("settings.backup.json"), "{name}");
            assert_eq!(settings(&root)["hero"], "Quincy", "{name}");
        }
    }

    #[test]
    fn damage_with_no_copy_starts_from_defaults_and_keeps_the_file() {
        let root = folder("no-copy");
        let path = root.join("settings.json");
        std::fs::write(&path, b"{\"hero\":\"Qui").unwrap();
        std::fs::write(root.join("settings.backup.json"), b"also damaged").unwrap();
        assert_eq!(startup(&path), Outcome::Defaults);
        assert!(settings(&root).as_object().unwrap().is_empty());
        assert_eq!(std::fs::read(root.join("settings.damaged.json")).unwrap(), b"{\"hero\":\"Qui");
        // The next change starts a new file, and the launch after it backs that up.
        crate::save_setting(&root, "hero", json!("Obyn"));
        assert_eq!(settings(&root), json!({"hero": "Obyn"}));
        assert_eq!(startup(&path), Outcome::Good);
        assert_eq!(read(&root.join("settings.backup.json")), json!({"hero": "Obyn"}));
    }

    #[test]
    fn a_folder_in_the_files_place_is_left_alone() {
        let root = folder("folder");
        let path = root.join("settings.json");
        std::fs::create_dir(&path).unwrap();
        assert_eq!(startup(&path), Outcome::Unreadable);
        assert!(path.is_dir());
        assert!(settings(&root).as_object().unwrap().is_empty());
    }

    #[test]
    fn a_save_keeps_the_other_keys_and_leaves_no_temporary_file() {
        let root = folder("save");
        let path = root.join("settings.json");
        std::fs::write(&path, GOOD).unwrap();
        crate::save_setting(&root, "hero", json!("Obyn"));
        let saved = settings(&root);
        assert_eq!(saved["hero"], "Obyn");
        assert_eq!(saved["mods"], json!(["practice-start"]));
        assert_eq!(saved["volumes"], json!([1.0, 0.5, 0.25]));
        assert!(!root.join("settings.json.tmp").exists());
    }

    #[test]
    fn only_an_object_is_ever_written() {
        let root = folder("object");
        let path = root.join("settings.json");
        std::fs::write(&path, GOOD).unwrap();
        assert!(write(&path, &json!([1, 2])).is_err());
        assert!(write(&path, &Value::Null).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), GOOD);
        assert!(!root.join("settings.json.tmp").exists());
    }

    #[test]
    fn a_save_that_cannot_be_written_keeps_the_old_file() {
        // The temporary file's name is taken by a folder, as a stand-in for any failed write.
        let root = folder("failed-save");
        let path = root.join("settings.json");
        std::fs::write(&path, GOOD).unwrap();
        std::fs::create_dir(root.join("settings.json.tmp")).unwrap();
        assert!(write(&path, &json!({"hero": "Obyn"})).is_err());
        crate::save_setting(&root, "hero", json!("Obyn"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), GOOD);
    }
}
